use eframe::egui;
use std::path::Path;
#[cfg(windows)]
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
#[cfg(windows)]
use wry::WebViewBuilderExtWindows;

use super::media_server::MediaServer;
use super::store::Version;

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum PlayerEvent {
    Presented {
        media_time: f64,
        generation: u64,
    },
    Metadata {
        duration: f64,
        video_width: u32,
        video_height: u32,
        generation: u64,
    },
    Playing {
        generation: u64,
    },
    Paused {
        generation: u64,
    },
    Ended {
        media_time: f64,
        generation: u64,
    },
    Error {
        #[serde(default)]
        code: u32,
        generation: u64,
    },
}

impl PlayerEvent {
    fn generation(&self) -> u64 {
        match self {
            Self::Presented { generation, .. }
            | Self::Metadata { generation, .. }
            | Self::Playing { generation }
            | Self::Paused { generation }
            | Self::Ended { generation, .. }
            | Self::Error { generation, .. } => *generation,
        }
    }
}

fn events_for_generation(events: Vec<PlayerEvent>, generation: u64) -> Vec<PlayerEvent> {
    events
        .into_iter()
        .filter(|event| event.generation() == generation)
        .collect()
}

#[cfg(windows)]
pub struct Player {
    server: Option<MediaServer>,
    context: Option<wry::WebContext>,
    view: Option<wry::WebView>,
    event_tx: std::sync::mpsc::Sender<PlayerEvent>,
    event_rx: std::sync::mpsc::Receiver<PlayerEvent>,
    media_version_id: Option<String>,
    generation: Arc<AtomicU64>,
    error: Option<String>,
}

#[cfg(not(windows))]
#[derive(Default)]
pub struct Player {
    error: Option<String>,
}

#[cfg(windows)]
impl Default for Player {
    fn default() -> Self {
        let (event_tx, event_rx) = std::sync::mpsc::channel();
        Self {
            server: None,
            context: None,
            view: None,
            event_tx,
            event_rx,
            media_version_id: None,
            generation: Arc::new(AtomicU64::new(0)),
            error: None,
        }
    }
}

#[cfg(windows)]
impl Player {
    pub fn take_events(&mut self) -> Vec<PlayerEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.event_rx.try_recv() {
            events.push(event)
        }
        events_for_generation(events, self.generation.load(Ordering::SeqCst))
    }
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn set_media(&mut self, version: &Version) -> Result<(), String> {
        if self.media_version_id.as_deref() == Some(&version.version_id) {
            return Ok(());
        }
        let server = self
            .server
            .as_ref()
            .ok_or("Le lecteur du Studio n’est pas démarré.")?;
        server.clear_media();
        let token = server.register(Path::new(&version.storage_path), &version.sha256)?;
        let url = server.media_url(&token);
        let source = serde_json::to_string(&url).map_err(|e| e.to_string())?;
        let generation = self
            .generation
            .fetch_add(1, Ordering::SeqCst)
            .saturating_add(1);
        let script = format!(
            "(()=>{{const apply=()=>{{if(typeof window.tcSetSource==='function')window.tcSetSource({source},0,{generation});else setTimeout(apply,100)}};apply()}})();"
        );
        if let Some(view) = &self.view {
            view.evaluate_script(&script)
                .map_err(|e| format!("Impossible de charger le rendu dans le lecteur : {e}"))?;
        }
        self.media_version_id = Some(version.version_id.clone());
        self.error = None;
        Ok(())
    }

    pub fn command(&mut self, name: &str, value: Option<f64>) -> Result<(), String> {
        if let Some(view) = &self.view {
            let value = value
                .map(|value| serde_json::to_string(&value).unwrap_or_else(|_| "0".into()))
                .unwrap_or_else(|| "null".into());
            let script = format!(
                "window.tcCommand({},{});",
                serde_json::to_string(name).map_err(|e| e.to_string())?,
                value
            );
            view.evaluate_script(&script)
                .map_err(|error| format!("Commande du lecteur impossible : {error}"))?;
        }
        Ok(())
    }

    fn clear_media_source(&mut self) {
        if self.media_version_id.take().is_some() {
            let generation = self
                .generation
                .fetch_add(1, Ordering::SeqCst)
                .saturating_add(1);
            if let Some(view) = &self.view {
                let script = format!("window.tcClearSource({generation});");
                if let Err(error) = view.evaluate_script(&script) {
                    self.error = Some(format!(
                        "Impossible d’effacer l’ancienne vidéo du lecteur : {error}"
                    ));
                }
            }
        }
        if let Some(server) = &self.server {
            server.clear_media();
        }
    }

    pub fn sync(
        &mut self,
        frame: &eframe::Frame,
        visible: bool,
        occluded_by_popup: bool,
        rect: Option<egui::Rect>,
        desktop_root: &Path,
        media: Option<&Version>,
    ) {
        if !visible || rect.is_none() {
            self.clear_media_source();
            if let Some(view) = &self.view {
                let _ = view.set_visible(false);
            }
            return;
        }
        if media.is_none() {
            self.clear_media_source();
            if let Some(view) = &self.view {
                let _ = view.set_visible(false);
            }
            return;
        }
        if occluded_by_popup {
            if let Some(view) = &self.view {
                let _ = view.set_visible(false);
            }
            return;
        }
        if self.server.is_none() {
            match MediaServer::start(&desktop_root.join("editing-studio")) {
                Ok(server) => self.server = Some(server),
                Err(error) => self.error = Some(error),
            }
        }
        let Some(rect) = rect else { return };
        if self.view.is_none() {
            let Some(server) = self.server.as_ref() else {
                return;
            };
            let profile = desktop_root.join("editing-studio-profile");
            if let Err(error) = std::fs::create_dir_all(&profile) {
                self.error = Some(format!(
                    "Impossible de créer le profil vidéo séparé : {error}"
                ));
                return;
            }
            let mut context = wry::WebContext::new(Some(profile));
            let event_tx = self.event_tx.clone();
            let generation = self.generation.clone();
            let base_url = server.base_url();
            let media_prefix = format!("http://{}/media/", server.address_for_internal_use());
            let ipc_tx = event_tx.clone();
            let builder = wry::WebViewBuilder::new_with_web_context(&mut context)
                .with_additional_browser_args(crate::browser_cdp::WEBVIEW2_BROWSER_ARGUMENTS)
                .with_url(base_url.as_str())
                .with_bounds(crate::webview_host::browser_bounds(rect))
                .with_focused(true)
                .with_clipboard(false)
                .with_navigation_handler(move |target| {
                    target == base_url || target.starts_with(&media_prefix)
                })
                .with_ipc_handler(move |request| {
                    let body = request.body();
                    if body.len() > 4096 {
                        return;
                    }
                    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
                        return;
                    };
                    if value.get("generation").and_then(serde_json::Value::as_u64)
                        != Some(generation.load(Ordering::SeqCst))
                    {
                        return;
                    }
                    if let Ok(message) = serde_json::from_value::<PlayerEvent>(value) {
                        let _ = ipc_tx.send(message);
                    }
                });
            match builder.build_as_child(frame) {
                Ok(view) => {
                    self.context = Some(context);
                    self.view = Some(view);
                    self.error = None;
                }
                Err(error) => {
                    self.context = Some(context);
                    self.error = Some(format!(
                        "WebView2 n’a pas pu créer le lecteur du Studio : {error}"
                    ));
                    return;
                }
            }
        }
        if let Some(view) = &self.view {
            if let Err(error) = view.set_bounds(crate::webview_host::browser_bounds(rect)) {
                self.error = Some(format!("Impossible d’ajuster la zone vidéo : {error}"));
            }
            if let Err(error) = view.set_visible(true) {
                self.error = Some(format!("Impossible d’afficher la zone vidéo : {error}"));
            }
        }
        if let Some(version) = media {
            if let Err(error) = self.set_media(version) {
                self.error = Some(error)
            }
        } else {
            self.clear_media_source();
        }
    }
}

#[cfg(not(windows))]
impl Player {
    pub fn take_events(&mut self) -> Vec<PlayerEvent> {
        Vec::new()
    }
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
    pub fn set_media(&mut self, _version: &Version) -> Result<(), String> {
        Err("La lecture WebView2 du Studio est disponible dans le logiciel Windows.".into())
    }
    pub fn command(&mut self, _name: &str, _value: Option<f64>) -> Result<(), String> {
        Ok(())
    }
    pub fn sync(
        &mut self,
        _frame: &eframe::Frame,
        _visible: bool,
        _occluded_by_popup: bool,
        _rect: Option<egui::Rect>,
        _desktop_root: &Path,
        _media: Option<&Version>,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::{PlayerEvent, events_for_generation};

    #[test]
    fn webview_camel_case_metadata_and_frame_messages_are_decoded() {
        let metadata: PlayerEvent = serde_json::from_str(
            r#"{"type":"metadata","duration":12.5,"videoWidth":1080,"videoHeight":1920,"generation":4}"#,
        ).unwrap();
        assert!(
            matches!(metadata, PlayerEvent::Metadata { duration, video_width: 1080, video_height: 1920, generation: 4 } if duration == 12.5)
        );
        let frame: PlayerEvent = serde_json::from_str(
            r#"{"type":"presented","mediaTime":1.25,"presentedFrames":38,"generation":4}"#,
        )
        .unwrap();
        assert!(
            matches!(frame, PlayerEvent::Presented { media_time, generation: 4 } if media_time == 1.25)
        );
    }

    #[test]
    fn queued_events_from_the_previous_video_are_discarded_after_switching_versions() {
        let stale: PlayerEvent = serde_json::from_str(
            r#"{"type":"metadata","duration":8.0,"videoWidth":1280,"videoHeight":720,"generation":3}"#,
        )
        .unwrap();
        let current: PlayerEvent = serde_json::from_str(
            r#"{"type":"metadata","duration":12.5,"videoWidth":1080,"videoHeight":1920,"generation":4}"#,
        )
        .unwrap();

        let events = events_for_generation(vec![stale, current], 4);

        assert_eq!(events.len(), 1);
        assert!(matches!(
            events[0],
            PlayerEvent::Metadata {
                duration: 12.5,
                generation: 4,
                ..
            }
        ));
    }
}
