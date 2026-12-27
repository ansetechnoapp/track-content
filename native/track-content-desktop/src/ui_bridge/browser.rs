//! Browser bridge state and commands for the UI v2 Navigator surface.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Default)]
pub struct BrowserViewportRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Debug, Default)]
pub struct BrowserViewportRequest {
    pub mode: String,
    pub visible: bool,
    pub rect: Option<BrowserViewportRect>,
    /// Une fenêtre modale couvre la page : le navigateur entier est masqué.
    pub overlay_occluding: bool,
    /// Surfaces flottantes à découper dans la page, en pixels logiques.
    pub occlusion_rects: Vec<BrowserViewportRect>,
}

#[derive(Default)]
pub struct UiV2BrowserHostState {
    pub snapshot: Value,
    /// PNG base64 par `faviconKey`, servis à la demande pour alléger l’état.
    pub favicons: Arc<HashMap<String, String>>,
    pub viewport: BrowserViewportRequest,
}

pub type SharedBrowserHostState = Arc<Mutex<UiV2BrowserHostState>>;

#[derive(Clone, Debug)]
pub enum BrowserUiCommand {
    ViewportSync,
    RailToggle,
    DockOverlaySet(bool),
    SessionSelect(String, Option<String>),
    SessionCreate(String),
    SessionRename(String, String),
    SessionDelete(String),
    SessionDetach(String),
    SessionRetryCatalog,
    PageCreate,
    PageActivate(i32),
    PageClose(i32),
    PageDiscard(i32),
    PageDetach(i32),
    PageReattach(i32),
    PageOpenInSession(String, String),
    Nav(String, Option<String>),
    MediaTogglePicker,
    MediaImport,
    MediaRetryDownloads,
    MediaReverify,
    MediaRetryFailures,
    MediaOpenFolder,
    MediaReleasePending,
    BookmarksRetry,
    BookmarksRetryMigration,
    ExtensionsSync,
    ExtensionsPickLocal(String),
    ExtensionsInstallLocal(String),
    ExtensionsSetEnabled(String, bool),
    ExtensionsRemove(String),
    ExtensionsApplyRestart,
    PresentationRetry,
    CloseRetry,
    ErrorsDismiss,
    ErrorsRetry,
}

/// État avant toute ouverture du Navigateur : rien ne tourne encore.
pub fn initial_snapshot() -> Value {
    json!({
        "surface": "navigator",
        "railCollapsed": false,
        "dockOverlayOpen": false,
        "principalView": true,
        "tabsLocked": false,
        "manualSessionActive": false,
        "humanVerificationGate": null,
        "activeSessionId": null,
        "catalogNeedsRetry": false,
        "catalogBusy": false,
        "catalogWriteBlocked": false,
        "sessions": [],
        "pages": [],
        "activePageId": null,
        "flow": {
            "active": false,
            "controlled": false,
            "nativeNavigationReady": false,
            "navigationReady": false,
            "navigationLocked": false,
            "controlsReady": false,
            "captureArming": false,
            "picking": false,
            "selectedCount": 0,
            "downloadRetryAvailable": false,
            "presentationPhase": "hidden",
            "presentationError": null,
            "closingTimedOut": false,
            "lastError": null,
            "status": "Préparation du navigateur…",
            "controllerNotice": null,
            "controllerError": null,
            "targetProject": null,
            "projectWarning": null,
            "importBlockReason": null,
            "pendingImport": null,
            "importReport": null
        },
        "bookmarks": {
            "state": "idle",
            "lastError": null,
            "retryAvailable": false,
            "migrationState": "idle",
            "migrationTransferred": 0,
            "migrationTotal": 0,
            "migrationError": null,
            "items": []
        },
        "extensions": {
            "items": [],
            "pendingRestart": false,
            "busy": false,
            "lastError": null
        },
        "footerErrors": {
            "messages": [],
            "showRetryBrowser": false
        },
        "signals": {
            "projectSelector": 0,
            "mediaImported": 0,
            "importedProjectId": ""
        }
    })
}
