use eframe::egui;
#[cfg(windows)]
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use std::{
    collections::HashMap,
    path::Path,
    sync::mpsc::{Receiver, TryRecvError},
};
#[cfg(windows)]
use wry::WebViewBuilderExtWindows;

use super::composition::{Composition, CompositionAsset};
use super::media_server::RenderUploadHandle;
use super::media_server::{MediaRegistrationHandle, MediaServer};
use super::store::Version;

#[cfg(windows)]
struct CompositionRegistrationMessage {
    composition_id: String,
    stamp: (String, u64, i64),
    result: Result<Vec<(String, String, String)>, String>,
}

#[derive(Clone, Copy)]
pub enum PlayerMedia<'a> {
    Review(&'a Version),
    Composition {
        composition: &'a Composition,
        playhead_us: i64,
        playing: bool,
    },
}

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
        #[serde(default)]
        message: Option<String>,
        generation: u64,
    },
    RenderProgress {
        run_id: String,
        frame: u64,
        frames: u64,
        generation: u64,
    },
    RenderComplete {
        run_id: String,
        frame_count: u64,
        width: u32,
        height: u32,
        fps_num: u32,
        fps_den: u32,
        pixi_version: String,
        backend: String,
        encoder: String,
        hardware_acceleration_requested: String,
        hardware_acceleration_selected: String,
        generation: u64,
    },
    RenderError {
        run_id: String,
        message: String,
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
            | Self::Error { generation, .. }
            | Self::RenderProgress { generation, .. }
            | Self::RenderComplete { generation, .. }
            | Self::RenderError { generation, .. } => *generation,
        }
    }
}

fn events_for_generation(events: Vec<PlayerEvent>, generation: u64) -> Vec<PlayerEvent> {
    events
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                PlayerEvent::RenderProgress { .. }
                    | PlayerEvent::RenderComplete { .. }
                    | PlayerEvent::RenderError { .. }
            ) || event.generation() == generation
        })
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
    media_composition_id: Option<String>,
    composition_asset_urls: HashMap<String, (String, String)>,
    composition_stamp: Option<(String, u64, i64)>,
    composition_registration_rx: Option<Receiver<CompositionRegistrationMessage>>,
    composition_registration_stamp: Option<(String, u64, i64)>,
    composition_failed_stamp: Option<(String, u64, i64)>,
    reader_was_active: bool,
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
            media_composition_id: None,
            composition_asset_urls: HashMap::new(),
            composition_stamp: None,
            composition_registration_rx: None,
            composition_registration_stamp: None,
            composition_failed_stamp: None,
            reader_was_active: false,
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
    pub fn composition_media_loading(&self) -> bool {
        self.composition_registration_rx.is_some()
    }

    pub fn set_media(&mut self, version: &Version) -> Result<(), String> {
        if self.media_version_id.as_deref() == Some(&version.version_id)
            && self.media_composition_id.is_none()
        {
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
        self.media_composition_id = None;
        self.composition_asset_urls.clear();
        self.composition_stamp = None;
        self.composition_failed_stamp = None;
        self.error = None;
        Ok(())
    }

    pub fn set_composition(
        &mut self,
        composition: &Composition,
        playhead_us: i64,
        playing: bool,
    ) -> Result<(), String> {
        let server = self
            .server
            .as_ref()
            .ok_or("Le lecteur du Studio n’est pas démarré.")?;
        if self.media_composition_id.as_deref() != Some(&composition.composition_id) {
            server.clear_media();
            self.composition_asset_urls.clear();
            self.media_version_id = None;
            self.composition_stamp = None;
            self.composition_failed_stamp = None;
            self.media_composition_id = Some(composition.composition_id.clone());
            let generation = self
                .generation
                .fetch_add(1, Ordering::SeqCst)
                .saturating_add(1);
            if let Some(view) = &self.view {
                let script = format!("window.tcClearSource({generation});");
                view.evaluate_script(&script).map_err(|error| {
                    format!("Impossible de changer le montage de l’aperçu : {error}")
                })?;
            }
        }
        let stamp = (
            composition.composition_id.clone(),
            composition.revision,
            composition.updated_at_ms,
        );
        if self.composition_failed_stamp.as_ref() == Some(&stamp) {
            return Err(self
                .error
                .clone()
                .unwrap_or_else(|| "Un média du montage n’a pas pu être chargé.".into()));
        }

        let referenced_assets = composition
            .assets
            .iter()
            .filter(|asset| {
                composition
                    .video_clips
                    .iter()
                    .any(|clip| clip.asset_id == asset.asset_id)
                    || composition
                        .audio_clips
                        .iter()
                        .any(|clip| clip.asset_id == asset.asset_id)
            })
            .collect::<Vec<_>>();
        let missing_assets = referenced_assets
            .iter()
            .filter(|asset| {
                !self
                    .composition_asset_urls
                    .get(&asset.asset_id)
                    .is_some_and(|(sha, _)| sha.eq_ignore_ascii_case(&asset.sha256))
            })
            .map(|asset| (*asset).clone())
            .collect::<Vec<_>>();
        if !missing_assets.is_empty() {
            if self.composition_registration_rx.is_none() {
                self.start_composition_registration(
                    composition.composition_id.clone(),
                    stamp,
                    missing_assets,
                )?;
            }
            return Ok(());
        }
        if self.composition_stamp.as_ref() == Some(&stamp) {
            return Ok(());
        }

        let asset_url = |asset: &CompositionAsset| {
            self.composition_asset_urls
                .get(&asset.asset_id)
                .map(|(_, url)| url.as_str())
        };
        let manifest = serde_json::json!({
            "width": composition.width,
            "height": composition.height,
            "fpsNum": composition.fps_num,
            "fpsDen": composition.fps_den,
            "durationUs": composition.duration_us(),
            "videoClips": composition.video_clips.iter().filter_map(|clip| {
                let asset = composition.asset(&clip.asset_id)?;
                Some(serde_json::json!({
                    "id": clip.clip_id,
                    "url": asset_url(asset)?,
                    "startUs": clip.start_us,
                    "sourceInUs": clip.source_in_us,
                    "durationUs": clip.duration_us,
                    "sourceFpsNum": asset.fps_num,
                    "sourceFpsDen": asset.fps_den
                }))
            }).collect::<Vec<_>>(),
            "textClips": composition.text_clips.iter().map(|clip| serde_json::json!({
                "id": clip.clip_id,
                "text": clip.text,
                "startUs": clip.start_us,
                "durationUs": clip.duration_us,
                "fontSizePx": clip.font_size_px,
                "color": clip.color_hex,
                "xPercent": clip.x_percent,
                "yPercent": clip.y_percent,
                "alignment": match clip.alignment {
                    super::composition::TextAlignment::Left => "left",
                    super::composition::TextAlignment::Center => "center",
                    super::composition::TextAlignment::Right => "right",
                },
                "bold": clip.bold
            })).collect::<Vec<_>>(),
            "audioClips": composition.audio_clips.iter().filter_map(|clip| {
                let asset = composition.asset(&clip.asset_id)?;
                Some(serde_json::json!({
                    "id": clip.clip_id,
                    "url": asset_url(asset)?,
                    "startUs": clip.start_us,
                    "sourceInUs": clip.source_in_us,
                    "durationUs": clip.duration_us,
                    "gain": clip.gain,
                    "fadeInUs": clip.fade_in_us,
                    "fadeOutUs": clip.fade_out_us
                }))
            }).collect::<Vec<_>>()
        });
        let source = serde_json::to_string(&manifest).map_err(|error| error.to_string())?;
        let generation = self
            .generation
            .fetch_add(1, Ordering::SeqCst)
            .saturating_add(1);
        let cursor_seconds = playhead_us.max(0) as f64 / 1_000_000.0;
        let cursor = serde_json::to_string(&cursor_seconds).map_err(|error| error.to_string())?;
        let script = format!(
            "(()=>{{const apply=()=>{{if(typeof window.tcSetComposition==='function')window.tcSetComposition({source},{cursor},{playing},{generation});else setTimeout(apply,100)}};apply()}})();"
        );
        if let Some(view) = &self.view {
            view.evaluate_script(&script).map_err(|error| {
                format!("Impossible de mettre à jour l’aperçu du montage : {error}")
            })?;
        }
        self.media_version_id = None;
        self.media_composition_id = Some(composition.composition_id.clone());
        self.composition_stamp = Some(stamp);
        self.error = None;
        Ok(())
    }

    pub fn begin_render_upload(&self, path: &Path) -> Result<RenderUploadHandle, String> {
        self.server
            .as_ref()
            .ok_or("Le serveur local du Studio n’est pas démarré.")?
            .begin_render_upload(path)
    }

    pub fn start_composition_render(
        &mut self,
        composition: &Composition,
        upload_url: &str,
        run_id: &str,
    ) -> Result<(), String> {
        let view = self
            .view
            .as_ref()
            .ok_or("Le lecteur intégré du Studio n’est pas prêt pour le rendu.")?;
        let referenced_assets = composition
            .assets
            .iter()
            .filter(|asset| {
                composition
                    .video_clips
                    .iter()
                    .any(|clip| clip.asset_id == asset.asset_id)
                    || composition
                        .audio_clips
                        .iter()
                        .any(|clip| clip.asset_id == asset.asset_id)
            })
            .collect::<Vec<_>>();
        let missing = referenced_assets.iter().find(|asset| {
            !self
                .composition_asset_urls
                .get(&asset.asset_id)
                .is_some_and(|(sha, _)| sha.eq_ignore_ascii_case(&asset.sha256))
        });
        if let Some(asset) = missing {
            return Err(format!(
                "Le média « {} » est encore en préparation dans l’aperçu.",
                asset.name
            ));
        }

        let asset_url = |asset: &CompositionAsset| {
            self.composition_asset_urls
                .get(&asset.asset_id)
                .map(|(_, url)| url.as_str())
        };
        let manifest = serde_json::json!({
            "width": composition.width,
            "height": composition.height,
            "fpsNum": composition.fps_num,
            "fpsDen": composition.fps_den,
            "durationUs": composition.duration_us(),
            "videoClips": composition.video_clips.iter().filter_map(|clip| {
                let asset = composition.asset(&clip.asset_id)?;
                Some(serde_json::json!({
                    "id": clip.clip_id,
                    "assetId": clip.asset_id,
                    "url": asset_url(asset)?,
                    "startUs": clip.start_us,
                    "sourceInUs": clip.source_in_us,
                    "durationUs": clip.duration_us,
                    "sourceFpsNum": asset.fps_num,
                    "sourceFpsDen": asset.fps_den
                }))
            }).collect::<Vec<_>>(),
            "textClips": composition.text_clips.iter().map(|clip| serde_json::json!({
                "id": clip.clip_id,
                "text": clip.text,
                "startUs": clip.start_us,
                "durationUs": clip.duration_us,
                "fontSizePx": clip.font_size_px,
                "color": clip.color_hex,
                "xPercent": clip.x_percent,
                "yPercent": clip.y_percent,
                "alignment": match clip.alignment {
                    super::composition::TextAlignment::Left => "left",
                    super::composition::TextAlignment::Center => "center",
                    super::composition::TextAlignment::Right => "right",
                },
                "bold": clip.bold
            })).collect::<Vec<_>>(),
            "audioClips": composition.audio_clips.iter().filter_map(|clip| {
                let asset = composition.asset(&clip.asset_id)?;
                Some(serde_json::json!({
                    "id": clip.clip_id,
                    "assetId": clip.asset_id,
                    "url": asset_url(asset)?,
                    "startUs": clip.start_us,
                    "sourceInUs": clip.source_in_us,
                    "durationUs": clip.duration_us,
                    "gain": clip.gain,
                    "fadeInUs": clip.fade_in_us,
                    "fadeOutUs": clip.fade_out_us
                }))
            }).collect::<Vec<_>>()
        });
        let generation = self
            .generation
            .fetch_add(1, Ordering::SeqCst)
            .saturating_add(1);
        let manifest = serde_json::to_string(&manifest).map_err(|error| error.to_string())?;
        let upload_url = serde_json::to_string(upload_url).map_err(|error| error.to_string())?;
        let run_id = serde_json::to_string(run_id).map_err(|error| error.to_string())?;
        let script = format!(
            "(()=>{{const started=Date.now();const apply=()=>{{if(typeof window.tcStartCompositionRender==='function')window.tcStartCompositionRender({manifest},{upload_url},{run_id},{generation});else if(Date.now()-started<30000)setTimeout(apply,100);else window.chrome.webview.postMessage(JSON.stringify({{type:'render_error',runId:{run_id},message:'Le moteur de rendu du lecteur n’a pas démarré.',generation:{generation}}}));}};apply()}})();"
        );
        view.evaluate_script(&script).map_err(|error| {
            format!("Impossible de démarrer le rendu dans le lecteur intégré : {error}")
        })?;
        self.error = None;
        Ok(())
    }

    pub fn cancel_composition_render(&mut self, run_id: &str) {
        let Ok(run_id) = serde_json::to_string(run_id) else {
            return;
        };
        if let Some(view) = &self.view {
            let _ = view.evaluate_script(&format!("window.tcCancelRender({run_id});"));
        }
    }

    pub fn remove_render_upload(&self, handle: &RenderUploadHandle, remove_file: bool) {
        if let Some(server) = &self.server {
            server.remove_render_upload(handle, remove_file);
        }
    }

    fn start_composition_registration(
        &mut self,
        composition_id: String,
        stamp: (String, u64, i64),
        assets: Vec<CompositionAsset>,
    ) -> Result<(), String> {
        let server = self
            .server
            .as_ref()
            .ok_or("Le lecteur du Studio n’est pas démarré.")?;
        let registration = server.registration_handle();
        let worker_composition_id = composition_id;
        let worker_stamp = stamp.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.composition_registration_rx = Some(rx);
        self.composition_registration_stamp = Some(stamp);
        std::thread::Builder::new()
            .name("studio-preview-media-register".into())
            .spawn(move || {
                let result = register_composition_assets(registration, assets);
                let _ = tx.send(CompositionRegistrationMessage {
                    composition_id: worker_composition_id,
                    stamp: worker_stamp,
                    result,
                });
            })
            .map_err(|error| {
                self.composition_registration_rx = None;
                self.composition_registration_stamp = None;
                self.error = Some(format!(
                    "Impossible de préparer les médias de l’aperçu : {error}"
                ));
                error.to_string()
            })?;
        Ok(())
    }

    fn poll_composition_registration(&mut self) {
        let Some(rx) = &self.composition_registration_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(message) => {
                self.composition_registration_rx = None;
                self.composition_registration_stamp = None;
                if self.media_composition_id.as_deref() == Some(&message.composition_id) {
                    match message.result {
                        Ok(assets) => {
                            for (asset_id, sha, url) in assets {
                                self.composition_asset_urls.insert(asset_id, (sha, url));
                            }
                            self.error = None;
                        }
                        Err(error) => {
                            self.composition_failed_stamp = Some(message.stamp);
                            self.error = Some(error);
                        }
                    }
                }
            }
            Err(TryRecvError::Disconnected) => {
                self.composition_registration_rx = None;
                self.composition_registration_stamp = None;
                self.error =
                    Some("La préparation des médias de l’aperçu s’est interrompue.".into());
            }
            Err(TryRecvError::Empty) => {}
        }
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
        if self.media_version_id.take().is_some() || self.media_composition_id.take().is_some() {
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
        self.composition_asset_urls.clear();
        self.composition_stamp = None;
        self.composition_failed_stamp = None;
    }

    fn hide_native_view(&mut self) {
        let hide_error = self
            .view
            .as_ref()
            .and_then(|view| view.set_visible(false).err());
        if let Some(error) = hide_error {
            self.error = Some(format!("Impossible de masquer le lecteur vidéo : {error}"));
            // A failed native hide must not leave a child HWND covering the egui canvas.
            self.view = None;
            self.context = None;
            self.media_version_id = None;
            self.media_composition_id = None;
            self.composition_asset_urls.clear();
            self.composition_stamp = None;
            self.composition_failed_stamp = None;
            self.reader_was_active = false;
            self.generation.fetch_add(1, Ordering::SeqCst);
        }
    }

    pub fn sync(
        &mut self,
        frame: &eframe::Frame,
        studio_active: bool,
        occluded_by_popup: bool,
        rect: Option<egui::Rect>,
        desktop_root: Option<&Path>,
        media: Option<PlayerMedia<'_>>,
    ) {
        self.poll_composition_registration();
        if !studio_active || rect.is_none() || media.is_none() || occluded_by_popup {
            let reader_area_available = studio_active && rect.is_some() && media.is_some();
            // Switching to the frame view should pause and hide the native child while
            // keeping its source loaded, so returning to the reader preserves its position.
            if self.reader_was_active && !reader_area_available {
                if let Err(error) = self.command("pause", None) {
                    self.error = Some(error);
                }
            }
            self.hide_native_view();
            if !reader_area_available {
                self.reader_was_active = false;
            }
            if !studio_active || media.is_none() {
                self.clear_media_source();
            }
            return;
        }

        let Some(rect) = rect else { return };
        let Some(media) = media else { return };
        if self.server.is_none() {
            let Some(desktop_root) = desktop_root else {
                self.error = Some("Le profil Desktop du Studio n’est pas accessible.".to_owned());
                return;
            };
            match MediaServer::start(&desktop_root.join("editing-studio")) {
                Ok(server) => self.server = Some(server),
                Err(error) => self.error = Some(error),
            }
        }
        if self.view.is_none() {
            let Some(server) = self.server.as_ref() else {
                return;
            };
            let Some(desktop_root) = desktop_root else {
                self.error = Some("Le profil Desktop du Studio n’est pas accessible.".to_owned());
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
            match view.set_visible(true) {
                Ok(()) => self.reader_was_active = true,
                Err(error) => {
                    self.reader_was_active = false;
                    self.error = Some(format!("Impossible d’afficher la zone vidéo : {error}"));
                }
            }
        }
        let result = match media {
            PlayerMedia::Review(version) => self.set_media(version),
            PlayerMedia::Composition {
                composition,
                playhead_us,
                playing,
            } => self.set_composition(composition, playhead_us, playing),
        };
        if let Err(error) = result {
            self.error = Some(error)
        }
    }
}

#[cfg(not(windows))]
impl Player {
    pub fn remove_render_upload(&self, _handle: &RenderUploadHandle, _remove_file: bool) {}

    pub fn cancel_composition_render(&mut self, _run_id: &str) {}
}

#[cfg(windows)]
fn register_composition_assets(
    registration: MediaRegistrationHandle,
    assets: Vec<CompositionAsset>,
) -> Result<Vec<(String, String, String)>, String> {
    let mut registered = Vec::with_capacity(assets.len());
    for asset in assets {
        let token = registration.register(Path::new(&asset.path), &asset.sha256)?;
        registered.push((asset.asset_id, asset.sha256, registration.media_url(&token)));
    }
    Ok(registered)
}

#[cfg(not(windows))]
impl Player {
    pub fn take_events(&mut self) -> Vec<PlayerEvent> {
        Vec::new()
    }
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
    pub fn composition_media_loading(&self) -> bool {
        false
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
        _studio_active: bool,
        _occluded_by_popup: bool,
        _rect: Option<egui::Rect>,
        _desktop_root: Option<&Path>,
        _media: Option<PlayerMedia<'_>>,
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
    fn webview_error_messages_are_preserved() {
        let error: PlayerEvent = serde_json::from_str(
            r#"{"type":"error","code":0,"message":"Current environment does not allow unsafe-eval","generation":4}"#,
        )
        .unwrap();
        assert!(matches!(
            error,
            PlayerEvent::Error {
                code: 0,
                message: Some(message),
                generation: 4
            } if message == "Current environment does not allow unsafe-eval"
        ));
    }

    #[test]
    fn pixi_player_csp_allows_dynamic_shader_helpers() {
        let player_html = include_str!("player.html");
        let csp = player_html
            .split("Content-Security-Policy\" content=\"")
            .nth(1)
            .and_then(|value| value.split('\"').next())
            .expect("player.html declares its local CSP");
        assert!(csp.contains("script-src 'unsafe-inline' 'unsafe-eval'"));
        assert!(csp.contains("default-src 'none'"));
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
