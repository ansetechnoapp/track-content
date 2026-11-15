use eframe::egui;
#[cfg(windows)]
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
#[cfg(windows)]
use std::time::{Duration, Instant};
use std::{
    collections::HashMap,
    path::Path,
    sync::mpsc::{Receiver, TryRecvError},
};
#[cfg(windows)]
use wry::WebViewBuilderExtWindows;

use super::composition::{Composition, CompositionAsset};
use super::media_server::{MediaRegistrationHandle, MediaServer, PreparedMedia};
use super::store::Version;

#[cfg(windows)]
struct CompositionRegistrationMessage {
    project_id: String,
    composition_id: String,
    stamp: (String, u64, i64),
    result: Result<Vec<(String, String, PreparedMedia)>, String>,
}

#[cfg(windows)]
struct CachedCompositionMedia {
    project_id: String,
    composition_id: String,
    asset_urls: HashMap<String, (String, String)>,
}

#[derive(Clone, Copy)]
pub enum PlayerMedia<'a> {
    Review(&'a Version),
    Composition {
        composition: &'a Composition,
        edit_revision: u64,
        playhead_us: i64,
        playing: bool,
        solo_track_id: Option<&'a str>,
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
    page_ready: Arc<AtomicBool>,
    event_tx: std::sync::mpsc::Sender<PlayerEvent>,
    event_rx: std::sync::mpsc::Receiver<PlayerEvent>,
    media_version_id: Option<String>,
    media_composition_project_id: Option<String>,
    media_composition_id: Option<String>,
    composition_asset_urls: HashMap<String, (String, String)>,
    inactive_composition_media: Option<CachedCompositionMedia>,
    composition_stamp: Option<(String, u64, i64)>,
    composition_edit_revision: Option<u64>,
    composition_playback_state: Option<bool>,
    composition_solo_track_id: Option<String>,
    composition_registration_rx: Option<Receiver<CompositionRegistrationMessage>>,
    composition_registration_stamp: Option<(String, u64, i64)>,
    composition_failed_stamp: Option<(String, u64, i64)>,
    reader_was_active: bool,
    generation: Arc<AtomicU64>,
    build_attempts: u32,
    build_retry_at: Option<Instant>,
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
            page_ready: Arc::new(AtomicBool::new(false)),
            event_tx,
            event_rx,
            media_version_id: None,
            media_composition_project_id: None,
            media_composition_id: None,
            composition_asset_urls: HashMap::new(),
            inactive_composition_media: None,
            composition_stamp: None,
            composition_edit_revision: None,
            composition_playback_state: None,
            composition_solo_track_id: None,
            composition_registration_rx: None,
            composition_registration_stamp: None,
            composition_failed_stamp: None,
            reader_was_active: false,
            generation: Arc::new(AtomicU64::new(0)),
            build_attempts: 0,
            build_retry_at: None,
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
        self.media_version_id = None;
        self.media_composition_project_id = None;
        self.media_composition_id = None;
        self.composition_asset_urls.clear();
        self.inactive_composition_media = None;
        self.composition_stamp = None;
        self.composition_edit_revision = None;
        self.composition_playback_state = None;
        self.composition_solo_track_id = None;
        self.composition_registration_rx = None;
        self.composition_registration_stamp = None;
        self.composition_failed_stamp = None;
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

    pub fn set_composition(
        &mut self,
        composition: &Composition,
        edit_revision: u64,
        playhead_us: i64,
        playing: bool,
        solo_track_id: Option<&str>,
    ) -> Result<(), String> {
        let _server = self
            .server
            .as_ref()
            .ok_or("Le lecteur du Studio n’est pas démarré.")?;
        if self.media_composition_project_id.as_deref() != Some(&composition.project_id)
            || self.media_composition_id.as_deref() != Some(&composition.composition_id)
        {
            let outgoing_media = match (
                self.media_composition_project_id.take(),
                self.media_composition_id.take(),
            ) {
                (Some(project_id), Some(composition_id)) => Some(CachedCompositionMedia {
                    project_id,
                    composition_id,
                    asset_urls: std::mem::take(&mut self.composition_asset_urls),
                }),
                _ => None,
            };
            let previous_media = self.inactive_composition_media.take();
            let (restored_media, previous_media) = match previous_media {
                Some(cached)
                    if cached.project_id == composition.project_id
                        && cached.composition_id == composition.composition_id =>
                {
                    (Some(cached), None)
                }
                cached => (None, cached),
            };
            self.inactive_composition_media = outgoing_media.or(previous_media);
            self.composition_asset_urls = restored_media
                .map(|cached| cached.asset_urls)
                .unwrap_or_default();
            self.media_composition_project_id = Some(composition.project_id.clone());
            self.media_composition_id = Some(composition.composition_id.clone());
            self.prune_cached_composition_media();
            self.media_version_id = None;
            self.composition_stamp = None;
            self.composition_edit_revision = None;
            self.composition_playback_state = None;
            self.composition_solo_track_id = None;
            self.composition_failed_stamp = None;
            self.composition_registration_rx = None;
            self.composition_registration_stamp = None;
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
        if self.composition_registration_rx.is_some() {
            // A result prepared for an earlier revision of this same
            // composition must not be published after an edit.
            self.composition_registration_stamp = Some(stamp.clone());
        }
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
                        .image_clips
                        .iter()
                        .any(|clip| clip.asset_id == asset.asset_id)
                    || composition
                        .quiz_clips
                        .iter()
                        .any(|clip| clip.clue_asset_id.as_deref() == Some(asset.asset_id.as_str()))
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
                    composition.project_id.clone(),
                    composition.composition_id.clone(),
                    stamp,
                    missing_assets,
                )?;
            }
            return Ok(());
        }
        if self.composition_stamp.as_ref() == Some(&stamp)
            && self.composition_edit_revision == Some(edit_revision)
            && self.composition_solo_track_id.as_deref() == solo_track_id
        {
            if self.composition_playback_state != Some(playing) {
                self.command(if playing { "play" } else { "pause" }, None)?;
                self.composition_playback_state = Some(playing);
            }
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
            "projectId": composition.project_id,
            "compositionId": composition.composition_id,
            "revision": composition.revision,
            "updatedAtMs": composition.updated_at_ms,
            "editRevision": edit_revision,
            "fpsNum": composition.fps_num,
            "fpsDen": composition.fps_den,
            "durationUs": composition.duration_us(),
            "sourceAudioMutedClipIds": &composition.source_audio_muted_clip_ids,
            "clipEffects": &composition.clip_effects,
            "tracks": composition.tracks.iter().map(|track| serde_json::json!({
                "id": track.track_id,
                "locked": track.locked,
                "visible": track.visible,
                "muted": solo_track_id.map_or(track.muted, |solo_id| solo_id != track.track_id.as_str())
            })).collect::<Vec<_>>(),
            "keyframes": &composition.keyframes,
            "textAudio": &composition.text_audio,
            "videoClips": composition.video_clips.iter().filter_map(|clip| {
                let asset = composition.asset(&clip.asset_id)?;
                Some(serde_json::json!({
                    "id": clip.clip_id,
                    "url": asset_url(asset)?,
                    "startUs": clip.start_us,
                    "sourceInUs": clip.source_in_us,
                    "durationUs": clip.duration_us,
                    "playbackRate": composition.video_playback_rate(&clip.clip_id),
                    "sourceAudioMuted": composition.source_audio_is_muted(&clip.clip_id)
                        || solo_track_id.is_some_and(|solo_id| solo_id != clip.track_id.as_str()),
                    "trackIndex": composition.track_index(&clip.track_id).unwrap_or_default(),
                    "sourceFpsNum": asset.fps_num,
                    "sourceFpsDen": asset.fps_den
                }))
            }).collect::<Vec<_>>(),
            "textClips": composition.text_clips.iter().map(|clip| serde_json::json!({
                "id": clip.clip_id,
                "text": clip.text,
                "startUs": clip.start_us,
                "durationUs": clip.duration_us,
                "trackIndex": composition.track_index(&clip.track_id).unwrap_or_default(),
                "fontSizePx": clip.font_size_px,
                "color": clip.color_hex,
                "xPercent": clip.x_percent,
                "yPercent": clip.y_percent,
                "alignment": match clip.alignment {
                    super::composition::TextAlignment::Left => "left",
                    super::composition::TextAlignment::Center => "center",
                    super::composition::TextAlignment::Right => "right",
                },
                "bold": clip.bold,
                "boxStyle": clip.box_style.as_ref().map(|style| serde_json::json!({
                    "widthPercent": style.width_percent,
                    "heightPercent": style.height_percent,
                    "backgroundColor": style.background_color_hex,
                    "borderColor": style.border_color_hex,
                    "borderWidthPx": style.border_width_px,
                    "cornerRadiusPx": style.corner_radius_px,
                    "paddingXPx": style.padding_x_px,
                    "paddingYPx": style.padding_y_px,
                    "proceduralFlagPattern": style.procedural_flag_pattern
                }))
            })).collect::<Vec<_>>(),
            "quizClips": composition.quiz_clips.iter().map(|clip| {
                let clue_url = clip.clue_asset_id.as_deref()
                    .and_then(|asset_id| composition.asset(asset_id))
                    .and_then(asset_url);
                serde_json::json!({
                    "id": clip.clip_id,
                    "startUs": clip.start_us,
                    "durationUs": clip.duration_us,
                    "trackIndex": composition.track_index(&clip.track_id).unwrap_or_default(),
                    "draft": clip.draft,
                    "subject": crate::quiz_video::SUBJECT_LABEL,
                    "backgroundColor": clip.background_color,
                    "accentColor": clip.accent_color,
                    "secondaryColor": clip.secondary_color,
                    "clueAssetId": clip.clue_asset_id,
                    "clueUrl": clue_url,
                    "ctaText": clip.cta_text
                })
            }).collect::<Vec<_>>(),
            "audioClips": composition.audio_clips.iter().filter_map(|clip| {
                let asset = composition.asset(&clip.asset_id)?;
                // Mute explicite, ou solo actif sur un autre clip.
                let treatments = &composition.text_audio.audio;
                let muted = if solo_track_id.is_some() {
                    solo_track_id.is_some_and(|track_id| track_id != clip.track_id.as_str())
                } else {
                    let any_solo = treatments.iter().any(|t| t.solo);
                    treatments
                        .iter()
                        .find(|t| t.clip_id == clip.clip_id)
                        .map_or(any_solo, |t| t.muted || (any_solo && !t.solo))
                };
                Some(serde_json::json!({
                    "id": clip.clip_id,
                    "url": asset_url(asset)?,
                    "startUs": composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us),
                    "sourceInUs": clip.source_in_us,
                    "durationUs": clip.duration_us,
                    "trackIndex": composition.track_index(&clip.track_id).unwrap_or_default(),
                    "kind": match clip.kind {
                        super::composition::AudioClipKind::Voiceover => "voiceover",
                        super::composition::AudioClipKind::Music => "music",
                        super::composition::AudioClipKind::Effect => "effect",
                    },
                    "gain": clip.gain,
                    "fadeInUs": clip.fade_in_us,
                    "fadeOutUs": clip.fade_out_us,
                    "muted": muted
                }))
            }).collect::<Vec<_>>(),
            "imageClips": composition.image_clips.iter().filter_map(|clip| {
                let asset = composition.asset(&clip.asset_id)?;
                Some(serde_json::json!({
                    "id": clip.clip_id,
                    "assetId": clip.asset_id,
                    "url": asset_url(asset)?,
                    "startUs": clip.start_us,
                    "durationUs": clip.duration_us,
                    "trackIndex": composition.track_index(&clip.track_id).unwrap_or_default()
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
        self.composition_edit_revision = Some(edit_revision);
        self.composition_solo_track_id = solo_track_id.map(str::to_owned);
        self.composition_playback_state = Some(playing);
        self.error = None;
        Ok(())
    }

    pub fn capture_composition_frame_png(
        &mut self,
        composition: &Composition,
        edit_revision: u64,
        timestamp_us: i64,
    ) -> Result<Receiver<Result<Vec<u8>, String>>, String> {
        let server = self
            .server
            .as_ref()
            .ok_or("Le lecteur du Studio n’est pas démarré.")?;
        let view = self
            .view
            .as_ref()
            .filter(|_| self.page_ready.load(Ordering::SeqCst))
            .ok_or("L’aperçu du montage n’est pas prêt pour la capture.")?;
        let (capture_id, receiver) = server.request_frame_capture()?;
        let capture_id_for_cancel = capture_id.clone();
        let request = serde_json::json!({
            "captureId":capture_id,
            "timestampUs":timestamp_us.max(0),
            "projectId":composition.project_id,
            "compositionId":composition.composition_id,
            "revision":composition.revision,
            "updatedAtMs":composition.updated_at_ms,
            "editRevision":edit_revision
        });
        let request = match serde_json::to_string(&request) {
            Ok(request) => request,
            Err(error) => {
                server.cancel_frame_capture(&capture_id_for_cancel);
                return Err(error.to_string());
            }
        };
        let script = format!(
            "(()=>{{const request={request};if(typeof window.tcCaptureCompositionFrame==='function')window.tcCaptureCompositionFrame(request);else fetch('/capture/'+encodeURIComponent(request.captureId),{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify({{error:'Le moteur de capture n’est pas initialisé.'}})}}).catch(()=>{{}})}})();"
        );
        if let Err(error) = view.evaluate_script(&script) {
            server.cancel_frame_capture(&capture_id_for_cancel);
            return Err(format!(
                "Impossible de lancer la capture de l’image : {error}"
            ));
        }
        Ok(receiver)
    }

    fn start_composition_registration(
        &mut self,
        project_id: String,
        composition_id: String,
        stamp: (String, u64, i64),
        assets: Vec<CompositionAsset>,
    ) -> Result<(), String> {
        let server = self
            .server
            .as_ref()
            .ok_or("Le lecteur du Studio n’est pas démarré.")?;
        let registration = server.registration_handle();
        let worker_project_id = project_id.clone();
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
                    project_id: worker_project_id,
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

    fn prune_cached_composition_media(&self) {
        let mut retained_tokens = std::collections::HashSet::new();
        for (_, url) in self.composition_asset_urls.values().chain(
            self.inactive_composition_media
                .iter()
                .flat_map(|cached| cached.asset_urls.values()),
        ) {
            if let Some(token) = composition_media_token(url) {
                retained_tokens.insert(token.to_owned());
            }
        }
        if let Some(server) = &self.server {
            server.retain_media_tokens(&retained_tokens);
        }
    }

    fn poll_composition_registration(&mut self) {
        let Some(rx) = &self.composition_registration_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(message) => {
                let registration_is_current = registration_result_matches_current(
                    self.media_composition_project_id.as_deref(),
                    self.media_composition_id.as_deref(),
                    self.composition_registration_stamp.as_ref(),
                    &message.project_id,
                    &message.composition_id,
                    &message.stamp,
                );
                self.composition_registration_rx = None;
                self.composition_registration_stamp = None;
                if registration_is_current {
                    match message.result {
                        Ok(assets) => {
                            let result = (|| -> Result<(), String> {
                                let registration = self
                                    .server
                                    .as_ref()
                                    .ok_or("Le lecteur du Studio n’est pas démarré.")?
                                    .registration_handle();
                                for (asset_id, sha, prepared) in assets {
                                    let token = registration.publish(prepared)?;
                                    self.composition_asset_urls
                                        .insert(asset_id, (sha, registration.media_url(&token)));
                                }
                                Ok(())
                            })();
                            self.prune_cached_composition_media();
                            if let Err(error) = result {
                                self.composition_failed_stamp = Some(message.stamp);
                                self.error = Some(error);
                            } else {
                                self.error = None;
                            }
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
            let name = serde_json::to_string(name).map_err(|e| e.to_string())?;
            let value = value
                .map(|value| serde_json::to_string(&value).unwrap_or_else(|_| "0".into()))
                .unwrap_or_else(|| "null".into());
            let script = format!(
                "(()=>{{const name={name};const value={value};let attempts=0;const apply=()=>{{if(typeof window.tcCommand==='function')window.tcCommand(name,value);else if(attempts++<200)setTimeout(apply,50)}};apply()}})();"
            );
            view.evaluate_script(&script)
                .map_err(|error| format!("Commande du lecteur impossible : {error}"))?;
        }
        Ok(())
    }

    fn clear_media_source(&mut self, preserve_inactive_cache: bool) {
        let had_version_source = self.media_version_id.take().is_some();
        let active_project_id = self.media_composition_project_id.take();
        let active_composition_id = self.media_composition_id.take();
        let outgoing_media = match (active_project_id, active_composition_id) {
            (Some(project_id), Some(composition_id)) => Some(CachedCompositionMedia {
                project_id,
                composition_id,
                asset_urls: std::mem::take(&mut self.composition_asset_urls),
            }),
            _ => None,
        };
        if had_version_source || outgoing_media.is_some() {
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
        self.composition_asset_urls.clear();
        self.composition_stamp = None;
        self.composition_edit_revision = None;
        self.composition_playback_state = None;
        self.composition_failed_stamp = None;
        self.composition_registration_rx = None;
        self.composition_registration_stamp = None;

        if preserve_inactive_cache {
            self.inactive_composition_media =
                outgoing_media.or_else(|| self.inactive_composition_media.take());
            self.prune_cached_composition_media();
        } else {
            self.inactive_composition_media = None;
            if let Some(server) = &self.server {
                server.clear_media();
            }
        }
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
            self.page_ready = Arc::new(AtomicBool::new(false));
            self.context = None;
            if let Some(server) = &self.server {
                server.clear_media();
            }
            self.media_version_id = None;
            self.media_composition_project_id = None;
            self.media_composition_id = None;
            self.composition_asset_urls.clear();
            self.inactive_composition_media = None;
            self.composition_stamp = None;
            self.composition_edit_revision = None;
            self.composition_playback_state = None;
            self.composition_failed_stamp = None;
            self.composition_registration_rx = None;
            self.composition_registration_stamp = None;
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
        let rect = rect.filter(|r| r.is_positive() && r.width() >= 40.0 && r.height() >= 40.0);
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
                self.clear_media_source(studio_active && media.is_none());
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
            // WebView2 allows one session per user data folder: retrying on every repaint
            // collides again with the browser process left by the previous attempt.
            if self
                .build_retry_at
                .is_some_and(|deadline| Instant::now() < deadline)
            {
                return;
            }
            let Some(server) = self.server.as_ref() else {
                return;
            };
            let Some(desktop_root) = desktop_root else {
                self.error = Some("Le profil Desktop du Studio n’est pas accessible.".to_owned());
                return;
            };
            let profile = desktop_root.join("editing-studio-profile");
            let profile_label = profile.display().to_string();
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
            let ready_url = base_url.clone();
            let page_ready = self.page_ready.clone();
            let media_prefix = format!("http://{}/media/", server.address_for_internal_use());
            let ipc_tx = event_tx.clone();
            let builder = wry::WebViewBuilder::new_with_web_context(&mut context)
                .with_additional_browser_args(crate::browser_cdp::WEBVIEW2_BROWSER_ARGUMENTS)
                .with_url(base_url.as_str())
                .with_bounds(crate::webview_host::browser_bounds(rect))
                .with_focused(true)
                .with_clipboard(false)
                .with_on_page_load_handler(move |event, target| {
                    if target == ready_url {
                        page_ready.store(
                            matches!(event, wry::PageLoadEvent::Finished),
                            Ordering::SeqCst,
                        );
                    }
                })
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
                    self.build_attempts = 0;
                    self.build_retry_at = None;
                    self.error = None;
                }
                Err(error) => {
                    self.context = Some(context);
                    self.build_attempts = self.build_attempts.saturating_add(1);
                    self.build_retry_at =
                        Some(Instant::now() + build_retry_delay(self.build_attempts));
                    self.error = Some(format!(
                        "WebView2 n’a pas pu créer le lecteur du Studio : {error} (profil {profile_label})"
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
        // Scripts evaluated in the initial empty document are discarded when /player
        // loads. Do not cache a source as applied before its document is ready.
        if !self.page_ready.load(Ordering::SeqCst) {
            return;
        }
        let result = match media {
            PlayerMedia::Review(version) => self.set_media(version),
            PlayerMedia::Composition {
                composition,
                edit_revision,
                playhead_us,
                playing,
                solo_track_id,
            } => self.set_composition(
                composition,
                edit_revision,
                playhead_us,
                playing,
                solo_track_id,
            ),
        };
        if let Err(error) = result {
            self.error = Some(error)
        }
    }
}

fn composition_media_token(url: &str) -> Option<&str> {
    let media_path = url.rsplit_once("/media/")?.1;
    let media_path = media_path.split(['?', '#']).next().unwrap_or_default();
    if let Some((token, extension)) = media_path.rsplit_once('.')
        && !token.is_empty()
        && !extension.is_empty()
        && extension.len() <= 16
        && extension.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return Some(token);
    }
    (!media_path.is_empty()).then_some(media_path)
}

#[cfg(windows)]
fn build_retry_delay(attempts: u32) -> Duration {
    Duration::from_millis(250u64 << attempts.saturating_sub(1).min(4))
}

#[cfg(windows)]
fn register_composition_assets(
    registration: MediaRegistrationHandle,
    assets: Vec<CompositionAsset>,
) -> Result<Vec<(String, String, PreparedMedia)>, String> {
    let mut registered = Vec::with_capacity(assets.len());
    for asset in assets {
        // Keep background preparation side-effect-free: stale worker results
        // can arrive while the UI prunes tokens owned by another composition.
        let prepared = registration.prepare(Path::new(&asset.path), &asset.sha256)?;
        registered.push((asset.asset_id, asset.sha256, prepared));
    }
    Ok(registered)
}

#[cfg(windows)]
fn registration_result_matches_current(
    current_project_id: Option<&str>,
    current_composition_id: Option<&str>,
    current_stamp: Option<&(String, u64, i64)>,
    result_project_id: &str,
    result_composition_id: &str,
    result_stamp: &(String, u64, i64),
) -> bool {
    current_project_id == Some(result_project_id)
        && current_composition_id == Some(result_composition_id)
        && current_stamp == Some(result_stamp)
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
    pub fn capture_composition_frame_png(
        &mut self,
        _composition: &Composition,
        _edit_revision: u64,
        _timestamp_us: i64,
    ) -> Result<Receiver<Result<Vec<u8>, String>>, String> {
        Err("La capture WebView2 du Studio est disponible dans le logiciel Windows.".into())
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
    use super::{PlayerEvent, composition_media_token, events_for_generation};

    #[test]
    fn composition_media_token_strips_image_extensions_and_keeps_legacy_urls() {
        assert_eq!(
            composition_media_token("http://127.0.0.1:4321/media/asset-token.jpg"),
            Some("asset-token")
        );
        assert_eq!(
            composition_media_token("http://127.0.0.1:4321/media/asset-token.webp?cache=1"),
            Some("asset-token")
        );
        assert_eq!(
            composition_media_token("http://127.0.0.1:4321/media/legacy-token"),
            Some("legacy-token")
        );
        assert_eq!(composition_media_token("http://127.0.0.1/player"), None);
    }

    #[cfg(windows)]
    #[test]
    fn composition_asset_worker_does_not_publish_before_ui_acceptance() {
        use super::register_composition_assets;
        use crate::editing_studio::{CompositionAsset, CompositionAssetKind, hash_file};
        use std::{
            fs,
            io::{Read, Write},
            net::TcpStream,
            time::Duration,
        };

        let root = std::env::temp_dir().join(format!(
            "studio-player-media-publication-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("source.mp4");
        fs::write(&path, b"0123456789").unwrap();
        let asset = CompositionAsset {
            asset_id: "asset-video".into(),
            kind: CompositionAssetKind::Video,
            name: "source.mp4".into(),
            path: path.to_string_lossy().into_owned(),
            sha256: hash_file(&path).unwrap(),
            duration_us: 1_000_000,
            width: 2,
            height: 2,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        };
        let server = super::super::media_server::MediaServer::start(&root).unwrap();
        let registration = server.registration_handle();

        let prepared = register_composition_assets(registration.clone(), vec![asset]).unwrap();
        assert_eq!(server.registered_media_count(), 0);

        // Model a composition switch pruning media while the worker result is
        // waiting for the UI thread to accept it.
        server.retain_media_tokens(&Default::default());
        assert_eq!(server.registered_media_count(), 0);

        let (asset_id, sha256, prepared_media) = prepared.into_iter().next().unwrap();
        assert_eq!(asset_id, "asset-video");
        assert!(!sha256.is_empty());
        let token = registration.publish(prepared_media).unwrap();
        assert_eq!(server.registered_media_count(), 1);

        let mut stream =
            TcpStream::connect_timeout(&server.address_for_internal_use(), Duration::from_secs(2))
                .unwrap();
        write!(
            stream,
            "GET /media/{token} HTTP/1.1\r\nHost: localhost\r\nRange: bytes=0-3\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 206 Partial Content"));
        assert!(response.ends_with("0123"));

        drop(server);
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn stale_composition_registration_stamp_is_rejected() {
        use super::registration_result_matches_current;

        let old_stamp = ("composition-1".to_owned(), 3, 100);
        let current_stamp = ("composition-1".to_owned(), 4, 120);
        assert!(!registration_result_matches_current(
            Some("project-1"),
            Some("composition-1"),
            Some(&current_stamp),
            "project-1",
            "composition-1",
            &old_stamp,
        ));
        assert!(registration_result_matches_current(
            Some("project-1"),
            Some("composition-1"),
            Some(&current_stamp),
            "project-1",
            "composition-1",
            &current_stamp,
        ));
    }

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

    #[cfg(windows)]
    #[test]
    fn failed_reader_builds_back_off_to_a_ceiling() {
        use super::{Duration, build_retry_delay};

        assert_eq!(build_retry_delay(1), Duration::from_millis(250));
        assert_eq!(build_retry_delay(2), Duration::from_millis(500));
        assert_eq!(build_retry_delay(3), Duration::from_millis(1_000));
        assert_eq!(build_retry_delay(4), Duration::from_millis(2_000));
        assert_eq!(build_retry_delay(5), Duration::from_millis(4_000));
        assert_eq!(build_retry_delay(u32::MAX), Duration::from_millis(4_000));
    }
}
