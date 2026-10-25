//! Versioned host/component contract, shared directly with the native client.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const MAX_MESSAGE: usize = 16 * 1024;
pub const MAX_PAGES: usize = 32;
pub const DEFAULT_HOME_URL: &str = "https://www.google.com/";
pub const PROTOCOL_VERSION: u32 = 6;
pub type PageId = i32;

#[allow(dead_code)] // Used by the shell; this shared protocol file is also compiled into the CEF host.
pub const fn is_current_presentation_revision(current: u64, received: u64) -> bool {
    current == received
}

#[allow(dead_code)] // Used by the CEF host; this shared protocol file is also compiled into Desktop.
pub const fn accepts_bounds_revision(current: u64, received: u64) -> bool {
    received >= current
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresentationPhase {
    #[default]
    Hidden,
    Preparing,
    Visible,
}

/// Accept only the stable profile key or a canonical lowercase UUID.
/// This is shared by the shell and the runtime so both reject ambiguous paths.
pub fn valid_session_id(id: &str) -> bool {
    if id == "default" {
        return true;
    }
    let bytes = id.as_bytes();
    bytes.len() == 36
        && [8, 13, 18, 23].iter().all(|&index| bytes[index] == b'-')
        && bytes.iter().enumerate().all(|(index, byte)| {
            if [8, 13, 18, 23].contains(&index) {
                true
            } else {
                byte.is_ascii_digit() || (b'a'..=b'f').contains(byte)
            }
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub schema_version: u32,
    pub parent_window: u64,
    pub parent_process_id: u32,
    pub bounds: Bounds,
    pub url: String,
    pub profile: PathBuf,
    pub log_file: PathBuf,
    pub port: u16,
    pub token: String,
    pub controlled: bool,
    pub session_id: String,
    pub session_ids: Vec<String>,
    #[serde(default)]
    pub startup_restore: Option<StartupRestore>,
    #[serde(default)]
    pub hide_chrome: bool,
    #[serde(default)]
    pub surface_policy: Option<SurfacePolicy>,
}

/// Runtime restrictions for local application pages embedded without the
/// browser's own toolbar. These policies are checked inside CEF, not only by
/// native toolbar actions, so redirects and page initiated navigations follow
/// the same rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SurfacePolicy {
    /// Exact HTTP origins allowed for top-level navigation. `None` preserves
    /// the Tools surface's current HTTP/HTTPS navigation behavior.
    #[serde(default)]
    pub navigation_origins: Option<Vec<String>>,
    pub download_directory: PathBuf,
    pub allowed_download_extensions: Vec<String>,
    pub filename_prefix: String,
    #[serde(default)]
    pub allow_data_downloads: bool,
    #[serde(default)]
    pub allow_blob_downloads: bool,
    /// Exact HTTP origins accepted for blob downloads. Data downloads are
    /// separately controlled by `allow_data_downloads`.
    #[serde(default)]
    pub download_origins: Option<Vec<String>>,
}

/// Arms a multi-page restore before CEF creates the first Browser. Page URLs
/// continue to arrive over the authenticated IPC channel after its native view
/// is ready; this summary closes the startup race without duplicating them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartupRestore {
    pub page_count: usize,
    pub active_index: usize,
}

impl StartupRestore {
    pub fn is_valid(self) -> bool {
        (2..=MAX_PAGES).contains(&self.page_count) && self.active_index < self.page_count
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Bounds, Command, Event, PROTOCOL_VERSION, PresentationPhase, StartupRestore,
        accepts_bounds_revision, is_current_presentation_revision,
    };

    #[test]
    fn startup_restore_accepts_only_a_valid_multi_page_selection() {
        assert!(
            StartupRestore {
                page_count: 2,
                active_index: 1,
            }
            .is_valid()
        );
        assert!(
            StartupRestore {
                page_count: 32,
                active_index: 0,
            }
            .is_valid()
        );
        assert!(
            !StartupRestore {
                page_count: 1,
                active_index: 0,
            }
            .is_valid()
        );
        assert!(
            !StartupRestore {
                page_count: 33,
                active_index: 0,
            }
            .is_valid()
        );
        assert!(
            !StartupRestore {
                page_count: 2,
                active_index: 2,
            }
            .is_valid()
        );
    }

    #[test]
    fn bounds_carries_a_revision_and_presentation_ack_is_versioned() {
        let command = Command::Bounds {
            bounds: Bounds {
                x: 0,
                y: 0,
                width: 1200,
                height: 800,
            },
            visible: true,
            presentation_revision: 7,
        };
        let value = serde_json::to_value(command).expect("encode bounds");
        assert_eq!(value["presentation_revision"], 7);
        assert_eq!(value["visible"], true);
        assert_eq!(PROTOCOL_VERSION, 6);

        let event = Event::PresentationChanged {
            presentation_revision: 7,
            phase: PresentationPhase::Preparing,
        };
        let value = serde_json::to_value(event).expect("encode presentation ack");
        assert_eq!(value["event"], "presentation_changed");
        assert_eq!(value["phase"], "preparing");
        assert_eq!(value["presentation_revision"], 7);
    }

    #[test]
    fn stale_presentation_events_and_bounds_are_rejected() {
        assert!(is_current_presentation_revision(9, 9));
        assert!(!is_current_presentation_revision(9, 8));
        assert!(accepts_bounds_revision(9, 9));
        assert!(accepts_bounds_revision(9, 10));
        assert!(!accepts_bounds_revision(9, 8));
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    BeginRestore {
        active_index: usize,
        page_count: usize,
    },
    RestorePage {
        url: String,
        session_id: String,
        restore_index: usize,
    },
    RegisterSession {
        session_id: String,
    },
    NewPage {
        session_id: String,
    },
    OpenUrlInSession {
        url: String,
        session_id: String,
    },
    FocusAddress,
    ActivatePage {
        page_id: PageId,
    },
    ClosePage {
        page_id: PageId,
    },
    Navigate {
        page_id: PageId,
        url: String,
    },
    ExecuteJavaScript {
        page_id: PageId,
        script: String,
    },
    EnsureSiteContentFolder {
        page_id: PageId,
        request_id: String,
    },
    ImportBookmark {
        page_id: PageId,
        request_id: String,
        title: String,
        url: String,
        occurrence: usize,
        folder_title: String,
    },
    Back {
        page_id: PageId,
    },
    Forward {
        page_id: PageId,
    },
    Reload {
        page_id: PageId,
    },
    Bounds {
        bounds: Bounds,
        visible: bool,
        presentation_revision: u64,
    },
    Close,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    PageTarget {
        page_id: PageId,
        target_id: String,
    },
    Hello {
        schema_version: u32,
        token: String,
        process_id: u32,
    },
    Created {
        page_id: PageId,
        window: u64,
        session_id: String,
    },
    PresentationChanged {
        presentation_revision: u64,
        phase: PresentationPhase,
    },
    PresentationError {
        presentation_revision: u64,
        message: String,
    },
    Activated {
        page_id: PageId,
        session_id: String,
    },
    PageClosed {
        page_id: PageId,
        session_id: String,
    },
    RestoreComplete {
        page_order: Vec<(PageId, String)>,
        active_page_id: Option<PageId>,
    },
    Page {
        page_id: PageId,
        session_id: String,
        title: String,
        url: String,
    },
    NavigationState {
        page_id: PageId,
        is_loading: bool,
        can_go_back: bool,
        can_go_forward: bool,
    },
    BookmarkOperationResult {
        request_id: String,
        item_id: Option<String>,
        error: Option<String>,
    },
    NavigationBlocked {
        target: String,
    },
    PopupBlocked {
        target: String,
    },
    DownloadStarted {
        filename: String,
    },
    DownloadRejected {
        filename: String,
    },
    DownloadCompleted {
        filename: String,
        success: bool,
    },
    Error {
        message: String,
    },
    Closed,
}
