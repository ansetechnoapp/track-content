//! Browser bridge state and commands for the UI v2 Navigator surface.

use serde_json::{Value, json};
use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SendError, Sender, channel};
use std::sync::{Arc, Mutex};

const MAX_COMMAND_OUTCOMES: usize = 128;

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
    pub command_outcomes: VecDeque<(u64, Option<String>)>,
}

impl UiV2BrowserHostState {
    pub fn record_command(&mut self, seq: u64, error: Option<String>) {
        if self.command_outcomes.len() >= MAX_COMMAND_OUTCOMES {
            self.command_outcomes.pop_front();
        }
        self.command_outcomes.push_back((seq, error));
    }

    /// Une commande navigateur est appliquée plus tard par le fil principal :
    /// `{"ok": true}` signifie « reçue », et cet état dit ce qu’elle est devenue.
    pub fn command_outcome(&self, seq: u64) -> Value {
        match self.command_outcomes.iter().find(|(done, _)| *done == seq) {
            Some((_, None)) => json!({"state": "applied"}),
            Some((_, Some(error))) => json!({"state": "refused", "error": error}),
            None if self
                .command_outcomes
                .front()
                .is_some_and(|(oldest, _)| seq < *oldest) =>
            {
                json!({"state": "expired"})
            }
            None => json!({"state": "pending"}),
        }
    }
}

thread_local! {
    static LAST_SENT: Cell<Option<u64>> = const { Cell::new(None) };
}

/// Numérote chaque commande pour que son émetteur puisse en suivre le résultat.
#[derive(Clone)]
pub struct BrowserCommandSender {
    tx: Sender<(u64, BrowserUiCommand)>,
    next: Arc<AtomicU64>,
}

impl BrowserCommandSender {
    pub fn channel() -> (Self, Receiver<(u64, BrowserUiCommand)>) {
        let (tx, rx) = channel();
        let next = Arc::new(AtomicU64::new(1));
        (Self { tx, next }, rx)
    }

    pub fn send(
        &self,
        command: BrowserUiCommand,
    ) -> Result<(), SendError<(u64, BrowserUiCommand)>> {
        let seq = self.next.fetch_add(1, Ordering::Relaxed);
        self.tx.send((seq, command))?;
        LAST_SENT.set(Some(seq));
        Ok(())
    }

    /// Numéro de la dernière commande envoyée par ce fil, rendu une seule fois.
    pub fn take_last_sent() -> Option<u64> {
        LAST_SENT.take()
    }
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
    ExtensionsUpdate(Option<String>, bool),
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
        "principalView": false,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_outcome_is_pending_then_final() {
        let (sender, receiver) = BrowserCommandSender::channel();
        sender.send(BrowserUiCommand::RailToggle).unwrap();
        let first = BrowserCommandSender::take_last_sent().unwrap();
        assert_eq!(BrowserCommandSender::take_last_sent(), None);
        sender.send(BrowserUiCommand::PageCreate).unwrap();
        let second = BrowserCommandSender::take_last_sent().unwrap();
        assert_eq!(
            receiver.try_iter().map(|(seq, _)| seq).collect::<Vec<_>>(),
            [first, second]
        );

        let mut state = UiV2BrowserHostState::default();
        assert_eq!(state.command_outcome(first)["state"], "pending");
        state.record_command(first, None);
        state.record_command(second, Some("Refus précis".into()));
        assert_eq!(state.command_outcome(first)["state"], "applied");
        assert_eq!(state.command_outcome(second)["error"], "Refus précis");
        for seq in 0..MAX_COMMAND_OUTCOMES as u64 {
            state.record_command(second + 1 + seq, None);
        }
        assert_eq!(state.command_outcome(first)["state"], "expired");
    }

    #[test]
    fn initial_snapshot_starts_on_dedicated_session_not_global_view() {
        let snap = initial_snapshot();
        assert_eq!(snap["principalView"], false);
    }
}
