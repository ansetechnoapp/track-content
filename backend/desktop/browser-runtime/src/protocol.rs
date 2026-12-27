//! Versioned host/component contract, shared directly with the native client.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[path = "../../src/offscreen_renderer_contract.rs"]
#[allow(dead_code)] // The CEF runtime consumes this shared contract; Desktop compiles it here too.
mod offscreen_renderer_contract;
#[allow(unused_imports)]
// These exports are consumed by the CEF runtime build of this shared file.
pub use offscreen_renderer_contract::{
    OffscreenRendererRoute, OffscreenRendererUrlClaims, parse_offscreen_renderer_url,
};

pub const MAX_MESSAGE: usize = 16 * 1024;
pub const MAX_PAGES: usize = 32;
pub const DEFAULT_HOME_URL: &str = "https://www.google.com/";
pub const PROTOCOL_VERSION: u32 = 14;
pub type PageId = i32;

fn is_false(value: &bool) -> bool {
    !*value
}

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
pub struct DipRect {
    /// Coordinates are in DIPs; their origin is defined by the owning field.
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl DipRect {
    #[allow(dead_code)] // Used by the CEF runtime; this shared protocol file is also compiled into Desktop.
    pub fn clipped_to(self, width: i32, height: i32) -> Option<Self> {
        let left = self.x.max(0).min(width.max(0));
        let top = self.y.max(0).min(height.max(0));
        let right = self.x.saturating_add(self.width).max(0).min(width.max(0));
        let bottom = self.y.saturating_add(self.height).max(0).min(height.max(0));
        (right > left && bottom > top).then_some(Self {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// The visible menu overlay is subtracted from the native viewport region.
    #[serde(default)]
    pub occlusion: Option<DipRect>,
    /// Identifies the local-tools menu even when it does not overlap the page.
    #[serde(default)]
    pub local_tools_menu_open: bool,
    /// The menu button rectangle, relative to the native parent, in DIPs.
    #[serde(default)]
    pub trigger_rect: Option<DipRect>,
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
    pub max_active_renderers: Option<usize>,
    #[serde(default)]
    pub startup_restore: Option<StartupRestore>,
    #[serde(default)]
    pub hide_chrome: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub offscreen_renderer_enabled: bool,
    #[serde(default)]
    pub surface_policy: Option<SurfacePolicy>,
    /// `"light"`, `"dark"`, or anything else to follow Windows.
    #[serde(default)]
    pub appearance: String,
    /// Unpacked extension directories shared across every session in this profile.
    #[serde(default)]
    pub shared_extension_dirs: Vec<PathBuf>,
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
    #[allow(dead_code)] // Used by the CEF runtime; this shared protocol file is also compiled into Desktop.
    pub fn is_valid(self) -> bool {
        (2..=MAX_PAGES).contains(&self.page_count) && self.active_index < self.page_count
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Bounds, Command, Config, DipRect, Event, PROTOCOL_VERSION, PresentationPhase,
        StartupRestore, accepts_bounds_revision, is_current_presentation_revision,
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
    fn legacy_config_does_not_enable_the_windowless_preview() {
        let config: Config = serde_json::from_value(serde_json::json!({
            "schema_version": PROTOCOL_VERSION,
            "parent_window": 1,
            "parent_process_id": 2,
            "bounds": {"x": 0, "y": 0, "width": 1, "height": 1},
            "url": "http://127.0.0.1/",
            "profile": "profile",
            "log_file": "cef.log",
            "port": 18999,
            "token": "test-token",
            "controlled": true,
            "session_id": "default",
            "session_ids": ["default"]
        }))
        .expect("deserialize the pre-preview component config");

        assert!(!config.offscreen_renderer_enabled);
        let serialized =
            serde_json::to_value(config).expect("serialize the pre-preview component config");
        assert!(serialized.get("offscreen_renderer_enabled").is_none());
    }

    #[test]
    fn bounds_carries_a_revision_and_presentation_ack_is_versioned() {
        let command = Command::Bounds {
            bounds: Bounds {
                x: 0,
                y: 0,
                width: 1200,
                height: 800,
                occlusion: Some(DipRect {
                    x: 900,
                    y: 0,
                    width: 200,
                    height: 300,
                }),
                local_tools_menu_open: true,
                trigger_rect: Some(DipRect {
                    x: 1000,
                    y: 4,
                    width: 28,
                    height: 28,
                }),
            },
            visible: true,
            presentation_revision: 7,
        };
        let value = serde_json::to_value(command).expect("encode bounds");
        assert_eq!(value["presentation_revision"], 7);
        assert_eq!(value["visible"], true);
        assert_eq!(value["bounds"]["occlusion"]["x"], 900);
        assert_eq!(value["bounds"]["local_tools_menu_open"], true);
        assert_eq!(value["bounds"]["trigger_rect"]["width"], 28);
        assert_eq!(PROTOCOL_VERSION, 14);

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
    fn download_start_carries_its_page_and_start_time() {
        let event = Event::DownloadStarted {
            filename: "flow-fixture.png".to_owned(),
            page_id: 12,
            page_url: "https://flow.google/project/current".to_owned(),
            started_at_us: 123_456,
        };
        let value = serde_json::to_value(event).expect("encode download start");
        assert_eq!(value["event"], "download_started");
        assert_eq!(value["page_id"], 12);
        assert_eq!(value["page_url"], "https://flow.google/project/current");
        assert_eq!(value["started_at_us"], 123_456);
    }

    #[test]
    fn renderer_authorization_command_and_ack_keep_all_correlation_ids() {
        let command = Command::SetOffscreenRendererAuthorization {
            request_id: "123e4567-e89b-12d3-a456-426614174000".into(),
            lease_id: "123e4567-e89b-12d3-a456-426614174001".into(),
            owner_run_id: "agent_run.123e4567-e89b-12d3-a456-426614174000".into(),
            url: Some("http://127.0.0.1:17384/?token=0123456789abcdef0123456789abcdef0123456789abcdef&projectId=00000001&runId=agent-run-123e4567-e89b-12d3-a456-426614174000&renderer=canvas-webcodecs&action=render&renderMode=cef_osr&tcRenderer=1".into()),
        };
        let command = serde_json::to_value(command).expect("encode authorization command");
        assert_eq!(command["command"], "set_offscreen_renderer_authorization");
        assert_eq!(
            command["request_id"],
            "123e4567-e89b-12d3-a456-426614174000"
        );
        assert_eq!(command["lease_id"], "123e4567-e89b-12d3-a456-426614174001");
        assert_eq!(
            command["owner_run_id"],
            "agent_run.123e4567-e89b-12d3-a456-426614174000"
        );
        assert!(command["url"].as_str().is_some());

        let event = Event::OffscreenRendererAuthorizationResult {
            request_id: "123e4567-e89b-12d3-a456-426614174000".into(),
            lease_id: "123e4567-e89b-12d3-a456-426614174001".into(),
            owner_run_id: "agent_run.123e4567-e89b-12d3-a456-426614174000".into(),
            accepted: true,
            error: None,
        };
        let event = serde_json::to_value(event).expect("encode authorization acknowledgement");
        assert_eq!(event["event"], "offscreen_renderer_authorization_result");
        assert_eq!(event["request_id"], command["request_id"]);
        assert_eq!(event["lease_id"], command["lease_id"]);
        assert_eq!(event["owner_run_id"], command["owner_run_id"]);
        assert_eq!(event["accepted"], true);
    }

    #[test]
    fn stale_presentation_events_and_bounds_are_rejected() {
        assert!(is_current_presentation_revision(9, 9));
        assert!(!is_current_presentation_revision(9, 8));
        assert!(accepts_bounds_revision(9, 9));
        assert!(accepts_bounds_revision(9, 10));
        assert!(!accepts_bounds_revision(9, 8));
    }

    #[test]
    fn discard_and_detach_commands_roundtrip() {
        for (command, name) in [
            (Command::DiscardPage { page_id: 17 }, "discard_page"),
            (Command::DetachPage { page_id: 17 }, "detach_page"),
            (Command::ReattachPage { page_id: 17 }, "reattach_page"),
        ] {
            let value = serde_json::to_value(&command).expect("serialize page lifecycle command");
            assert_eq!(value["command"], name);
            assert_eq!(value["page_id"], 17);
            let decoded: Command =
                serde_json::from_value(value).expect("deserialize page lifecycle command");
            let roundtrip = serde_json::to_value(decoded).expect("serialize command again");
            assert_eq!(roundtrip["command"], name);
            assert_eq!(roundtrip["page_id"], 17);
        }

        let discarded = Event::PageDiscarded {
            page_id: 17,
            session_id: "default".to_owned(),
            url: "https://example.com/".to_owned(),
            title: "Example".to_owned(),
        };
        let value = serde_json::to_value(discarded).expect("serialize discard event");
        assert_eq!(value["event"], "page_discarded");
        assert_eq!(value["session_id"], "default");

        let detached = Event::PageDetached {
            page_id: 17,
            session_id: "default".to_owned(),
            detached: true,
        };
        let value = serde_json::to_value(detached).expect("serialize detach event");
        assert_eq!(value["event"], "page_detached");
        assert_eq!(value["detached"], true);
    }

    #[test]
    fn legacy_config_defaults_max_active_renderers() {
        let config: Config = serde_json::from_value(serde_json::json!({
            "schema_version": PROTOCOL_VERSION,
            "parent_window": 1,
            "parent_process_id": 2,
            "bounds": {"x": 0, "y": 0, "width": 1, "height": 1},
            "url": "http://127.0.0.1/",
            "profile": "profile",
            "log_file": "cef.log",
            "port": 18999,
            "token": "test-token",
            "controlled": true,
            "session_id": "default",
            "session_ids": ["default"]
        }))
        .expect("deserialize config without renderer limit");
        assert_eq!(config.max_active_renderers, None);
    }

    #[test]
    fn appearance_and_background_are_optional_on_the_wire() {
        let config: Config = serde_json::from_value(serde_json::json!({
            "schema_version": PROTOCOL_VERSION,
            "parent_window": 1,
            "parent_process_id": 2,
            "bounds": {"x": 0, "y": 0, "width": 1, "height": 1},
            "url": "http://127.0.0.1/",
            "profile": "profile",
            "log_file": "cef.log",
            "port": 18999,
            "token": "test-token",
            "controlled": true,
            "session_id": "default",
            "session_ids": ["default"]
        }))
        .expect("deserialize config without appearance");
        assert_eq!(config.appearance, "");

        let command: Command = serde_json::from_value(serde_json::json!({
            "command": "open_url_in_session",
            "url": "https://example.com/",
            "session_id": "default"
        }))
        .expect("a page opens in the foreground unless asked otherwise");
        assert!(matches!(
            command,
            Command::OpenUrlInSession {
                background: false,
                ..
            }
        ));

        let value = serde_json::to_value(Command::SetAppearance {
            appearance: "dark".to_owned(),
        })
        .expect("encode appearance");
        assert_eq!(
            value,
            serde_json::json!({"command": "set_appearance", "appearance": "dark"})
        );
    }

    #[test]
    fn page_target_names_its_session_and_shell_shortcuts_are_plain_tokens() {
        let value = serde_json::to_value(Event::PageTarget {
            page_id: 4,
            target_id: "TARGET".to_owned(),
            session_id: "default".to_owned(),
        })
        .expect("encode page target");
        assert_eq!(value["event"], "page_target");
        assert_eq!(value["session_id"], "default");
        assert!(
            serde_json::from_value::<Event>(serde_json::json!({
                "event": "page_target",
                "page_id": 4,
                "target_id": "TARGET"
            }))
            .is_err(),
            "une cible sans session propriétaire doit être refusée"
        );

        let value = serde_json::to_value(Event::ShellShortcut {
            shortcut: "toggle_browser".to_owned(),
        })
        .expect("encode shell shortcut");
        assert_eq!(
            value,
            serde_json::json!({"event": "shell_shortcut", "shortcut": "toggle_browser"})
        );
    }

    #[test]
    fn restore_page_defaults_title_and_lazy_load_on_the_wire() {
        let minimal: Command = serde_json::from_value(serde_json::json!({
            "command": "restore_page",
            "url": "https://example.org/",
            "session_id": "default",
            "restore_index": 2
        }))
        .expect("deserialize minimal restore_page");
        assert!(matches!(
            minimal,
            Command::RestorePage {
                ref url,
                ref session_id,
                restore_index: 2,
                ref title,
                load: false,
            } if url == "https://example.org/" && session_id == "default" && title.is_empty()
        ));

        let full = Command::RestorePage {
            url: "https://example.org/work".to_owned(),
            session_id: "default".to_owned(),
            restore_index: 4,
            title: "Work tab".to_owned(),
            load: true,
        };
        let encoded = serde_json::to_value(&full).expect("encode full restore_page");
        assert_eq!(encoded["command"], "restore_page");
        assert_eq!(encoded["title"], "Work tab");
        assert_eq!(encoded["load"], true);
        let decoded: Command = serde_json::from_value(encoded).expect("decode full restore_page");
        assert!(matches!(
            decoded,
            Command::RestorePage {
                ref url,
                ref session_id,
                restore_index: 4,
                ref title,
                load: true,
            } if url == "https://example.org/work" && session_id == "default" && title == "Work tab"
        ));
    }

    #[test]
    fn occlusion_rect_is_clipped_to_the_viewport() {
        assert_eq!(
            DipRect {
                x: -12,
                y: 40,
                width: 80,
                height: 500
            }
            .clipped_to(60, 300),
            Some(DipRect {
                x: 0,
                y: 40,
                width: 60,
                height: 260
            })
        );
        assert_eq!(
            DipRect {
                x: 61,
                y: 40,
                width: 8,
                height: 20
            }
            .clipped_to(60, 300),
            None
        );
        assert_eq!(
            DipRect {
                x: 10,
                y: 20,
                width: -5,
                height: 10
            }
            .clipped_to(60, 300),
            None
        );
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
        #[serde(default)]
        title: String,
        #[serde(default)]
        load: bool,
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
        /// Une page d’arrière-plan ne remplace jamais la page affichée.
        #[serde(default)]
        background: bool,
    },
    FocusAddress,
    ActivatePage {
        page_id: PageId,
    },
    DiscardPage {
        page_id: PageId,
    },
    DetachPage {
        page_id: PageId,
    },
    ReattachPage {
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
    /// Change the single authorized renderer URL. `None` clears the URL for
    /// the matching lease. The result is acknowledged asynchronously.
    SetOffscreenRendererAuthorization {
        request_id: String,
        lease_id: String,
        owner_run_id: String,
        url: Option<String>,
    },
    Bounds {
        bounds: Bounds,
        visible: bool,
        presentation_revision: u64,
    },
    /// Fige les onglets pendant une capture ou un import : les raccourcis de
    /// Chromium respectent le même verrou que les boutons de Track Content.
    SetCaptureLock {
        locked: bool,
    },
    /// Thème des surfaces Chromium; mêmes valeurs que `Config::appearance`.
    SetAppearance {
        appearance: String,
    },
    Close,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    /// Cible CDP d’une page et session propriétaire : un agent ne doit jamais
    /// atteindre la page d’un autre compte.
    PageTarget {
        page_id: PageId,
        target_id: String,
        session_id: String,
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
    OffscreenRendererAuthorizationResult {
        request_id: String,
        lease_id: String,
        owner_run_id: String,
        accepted: bool,
        error: Option<String>,
    },
    Activated {
        page_id: PageId,
        session_id: String,
    },
    PageDiscarded {
        page_id: PageId,
        session_id: String,
        url: String,
        title: String,
    },
    PageDetached {
        page_id: PageId,
        session_id: String,
        detached: bool,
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
        #[serde(default)]
        page_id: PageId,
        #[serde(default)]
        page_url: String,
        #[serde(default)]
        started_at_us: i64,
    },
    DownloadRejected {
        filename: String,
    },
    DownloadCompleted {
        filename: String,
        success: bool,
    },
    /// Icône de la page; les deux champs vides retirent une icône périmée.
    FaviconUpdated {
        page_id: PageId,
        favicon_key: Option<String>,
        png_base64: Option<String>,
    },
    /// Refus ou limite à expliquer : la session de navigation continue.
    Notice {
        message: String,
    },
    /// Raccourci global de Track Content frappé dans une page :
    /// `command_palette`, `toggle_browser`, `toggle_rail` ou `toggle_sessions`.
    ShellShortcut {
        shortcut: String,
    },
    /// Défaut qui invalide la session de navigation.
    Error {
        message: String,
    },
    Closed,
}
