//! Versioned host/component contract, shared directly with the native client.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const MAX_MESSAGE: usize = 16 * 1024;
pub const MAX_PAGES: usize = 32;
pub const DEFAULT_HOME_URL: &str = "https://www.google.com/";
pub type PageId = i32;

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
    pub port: u16,
    pub token: String,
    pub controlled: bool,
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
    },
    NewPage,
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
    ImportBookmark {
        page_id: PageId,
        request_id: String,
        title: String,
        url: String,
        occurrence: usize,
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
    },
    Close,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    Hello {
        schema_version: u32,
        token: String,
        process_id: u32,
    },
    Created {
        page_id: PageId,
        window: u64,
    },
    Activated {
        page_id: PageId,
    },
    PageClosed {
        page_id: PageId,
    },
    RestoreComplete,
    Page {
        page_id: PageId,
        title: String,
        url: String,
    },
    BookmarkImportResult {
        request_id: String,
        bookmark_id: Option<String>,
        error: Option<String>,
    },
    Error {
        message: String,
    },
    Closed,
}
