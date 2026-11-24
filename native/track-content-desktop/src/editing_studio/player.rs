use std::{collections::VecDeque, path::Path, sync::mpsc::Receiver};

use eframe::egui;

use super::last_frame_timestamp_us;
use super::{
    Composition, CompositionPreviewAsset, Version,
    native_playback::{AudioMeterReadout, NativePlaybackEngine},
};

#[derive(Clone, Copy)]
pub enum PlayerMedia<'a> {
    Review {
        version: &'a Version,
        playhead_us: i64,
        playing: bool,
    },
    ReferenceFile {
        slot_id: &'a str,
        path: &'a Path,
        sha256: &'a str,
        duration_us: i64,
        width: u32,
        height: u32,
        fps_num: u32,
        fps_den: u32,
        playhead_us: i64,
        playing: bool,
        max_preview_long_edge: u32,
    },
    CompositionPreview {
        asset: &'a CompositionPreviewAsset,
        playhead_us: i64,
        playing: bool,
    },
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

#[derive(Default)]
pub struct Player {
    engine: NativePlaybackEngine,
    events: VecDeque<PlayerEvent>,
    generation: u64,
    seek_generation: u64,
    pending_seek_us: Option<i64>,
    current_media_key: Option<String>,
    current_playing: Option<bool>,
    pending_playing: Option<bool>,
    last_presented_us: Option<i64>,
    last_metadata_key: Option<String>,
    error: Option<String>,
    context: Option<egui::Context>,
}

impl Player {
    pub fn is_playing(&self) -> bool {
        self.current_playing.unwrap_or(false)
    }

    pub fn take_events(&mut self) -> Vec<PlayerEvent> {
        self.events.drain(..).collect()
    }

    pub fn is_current_event(&self, event: &PlayerEvent) -> bool {
        event.generation() == self.generation
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref().or_else(|| self.engine.error())
    }

    pub fn composition_media_loading(&self) -> bool {
        self.engine.is_loading()
    }

    pub fn motion_cache_status(&self) -> Option<&str> {
        self.engine.motion_cache_status()
    }

    pub fn paint_composition(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        composition: &Composition,
        time_us: i64,
        solo_track_id: Option<&str>,
    ) {
        self.engine
            .paint_composition(painter, rect, composition, time_us, solo_track_id);
    }

    pub fn paint_review(&self, painter: &egui::Painter, rect: egui::Rect) {
        self.engine.paint_review(painter, rect);
    }

    pub fn capture_composition_frame_png(
        &mut self,
        composition: &Composition,
        _edit_revision: u64,
        timestamp_us: i64,
    ) -> Result<Receiver<Result<Vec<u8>, String>>, String> {
        self.engine
            .capture_composition_frame_png(composition, timestamp_us)
    }

    pub fn command(&mut self, name: &str, value: Option<f64>) -> Result<(), String> {
        match name {
            "seek" => {
                let seconds = value.unwrap_or(0.0).max(0.0);
                self.pending_seek_us = Some((seconds * 1_000_000.0).round() as i64);
                self.seek_generation = self.seek_generation.saturating_add(1);
            }
            "stop" => {
                self.pending_playing = Some(false);
                self.pending_seek_us = Some(0);
                self.seek_generation = self.seek_generation.saturating_add(1);
                self.engine.pause_at_current_time();
            }
            "play" => {
                self.pending_playing = Some(true);
            }
            "pause" => {
                self.pending_playing = Some(false);
                let time_us = self.engine.pause_at_current_time();
                self.pending_seek_us = Some(time_us);
                self.seek_generation = self.seek_generation.saturating_add(1);
            }
            "mute" => self
                .engine
                .set_master_muted(value.is_some_and(|value| value > 0.5)),
            "volume" => {
                let volume = value
                    .filter(|value| value.is_finite())
                    .unwrap_or(1.0)
                    .clamp(0.0, 1.0) as f32;
                self.engine.set_master_volume(volume);
            }
            "actual" => self.engine.set_review_actual_size(true),
            "fit" => self.engine.set_review_actual_size(false),
            // Écoute seulement : le volume de sortie et la mesure restent ce
            // qu'ils sont, seule la destination change.
            "mono" => self
                .engine
                .set_monitor_mono(value.is_some_and(|value| value > 0.5)),
            "dim" => self
                .engine
                .set_monitor_dim(value.is_some_and(|value| value > 0.5)),
            _ => return Err(format!("Commande lecteur inconnue : {name}")),
        }
        if let Some(context) = &self.context {
            context.request_repaint();
        }
        Ok(())
    }

    /// Mesure live du mix, pour la console de mixage et les badges.
    pub(crate) fn meter_readout(&self) -> AudioMeterReadout {
        self.engine.meter_readout()
    }

    /// État réel de l'écoute mono, lu sur le moteur : une capsule d'interface
    /// ne peut pas afficher un état que le son ne suit pas.
    pub(crate) fn monitor_mono_enabled(&self) -> bool {
        self.engine.monitor_mono_enabled()
    }

    pub(crate) fn set_monitor_mono(&mut self, enabled: bool) {
        let _ = self.command("mono", Some(if enabled { 1.0 } else { 0.0 }));
    }

    /// État réel de l'écoute atténuée.
    pub(crate) fn monitor_dim_enabled(&self) -> bool {
        self.engine.monitor_dim_enabled()
    }

    pub(crate) fn set_monitor_dim(&mut self, enabled: bool) {
        let _ = self.command("dim", Some(if enabled { 1.0 } else { 0.0 }));
    }

    /// Niveau d'écoute du moteur, tel que le slider doit le montrer.
    pub(crate) fn listen_level(&self) -> f32 {
        self.engine.master_volume()
    }

    pub(crate) fn set_listen_level(&mut self, level: f32) {
        let _ = self.command("volume", Some(f64::from(level)));
    }

    /// Coupure du bus master, pour la tranche Master de la console.
    pub(crate) fn listen_muted(&self) -> bool {
        self.engine.master_muted()
    }

    pub(crate) fn set_listen_muted(&mut self, muted: bool) {
        let _ = self.command("mute", Some(if muted { 1.0 } else { 0.0 }));
    }

    pub fn sync(
        &mut self,
        ctx: &egui::Context,
        studio_active: bool,
        occluded_by_popup: bool,
        rect: Option<egui::Rect>,
        ffmpeg: Option<&Path>,
        media: Option<PlayerMedia<'_>>,
    ) {
        self.context = Some(ctx.clone());
        let rect =
            rect.filter(|rect| rect.is_positive() && rect.width() >= 40.0 && rect.height() >= 40.0);
        let visible = studio_active && rect.is_some() && !occluded_by_popup && media.is_some();
        if !visible {
            if self.current_playing == Some(true) {
                let time_us = self.engine.pause_at_current_time();
                self.current_playing = Some(false);
                self.push_presented(time_us);
                self.events.push_back(PlayerEvent::Paused {
                    generation: self.generation,
                });
            }
            if media.is_none() || !studio_active {
                self.engine.clear_active_media();
                self.current_media_key = None;
                self.current_playing = None;
                self.last_presented_us = None;
                self.last_metadata_key = None;
                self.pending_seek_us = None;
                self.pending_playing = None;
                self.generation = self.generation.saturating_add(1);
            }
            return;
        }

        let Some(media) = media else { return };
        match media {
            PlayerMedia::Review {
                version,
                playhead_us,
                playing,
            } => {
                let requested_playing = playing;
                let playing = self.effective_playing(playing);
                let key = format!("review:{}:{}", version.version_id, version.sha256);
                let media_changed = self.current_media_key.as_deref() != Some(key.as_str());
                if media_changed {
                    self.begin_new_media(key.clone());
                }
                let seek_us = self.pending_seek_us.take().unwrap_or(playhead_us).max(0);
                let (time_us, _) = self.engine.sync_review(
                    ctx,
                    ffmpeg,
                    version,
                    seek_us,
                    playing,
                    self.seek_generation,
                );
                self.publish_metadata(
                    &key,
                    version.duration_seconds(),
                    version.width,
                    version.height,
                );
                self.reconcile_play_state(requested_playing, playing);
                if time_us >= version.duration_us && playing {
                    self.engine.set_position(version.duration_us, false);
                    self.events.push_back(PlayerEvent::Ended {
                        media_time: version.duration_seconds(),
                        generation: self.generation,
                    });
                    self.publish_play_state(false);
                    self.push_presented(version.duration_us);
                } else {
                    self.push_presented(time_us);
                }
            }
            PlayerMedia::ReferenceFile {
                slot_id,
                path,
                sha256,
                duration_us,
                width,
                height,
                fps_num,
                fps_den,
                playhead_us,
                playing,
                max_preview_long_edge,
            } => {
                let requested_playing = playing;
                let playing = self.effective_playing(playing);
                let key = format!("ref:{slot_id}:{sha256}");
                if self.current_media_key.as_deref() != Some(key.as_str()) {
                    self.begin_new_media(key.clone());
                }
                let seek_us = self
                    .pending_seek_us
                    .take()
                    .unwrap_or(playhead_us)
                    .clamp(0, last_frame_timestamp_us(duration_us, fps_num, fps_den));
                let (time_us, _) = self.engine.sync_reference_file(
                    ctx,
                    ffmpeg,
                    slot_id,
                    path,
                    sha256,
                    duration_us,
                    width,
                    height,
                    fps_num,
                    fps_den,
                    seek_us,
                    playing,
                    self.seek_generation,
                    max_preview_long_edge,
                );
                self.publish_metadata(&key, duration_us.max(0) as f64 / 1_000_000.0, width, height);
                self.reconcile_play_state(requested_playing, playing);
                if time_us >= duration_us && playing {
                    self.engine.set_position(duration_us.max(0), false);
                    self.events.push_back(PlayerEvent::Ended {
                        media_time: duration_us.max(0) as f64 / 1_000_000.0,
                        generation: self.generation,
                    });
                    self.publish_play_state(false);
                    self.push_presented(duration_us.max(0));
                } else {
                    self.push_presented(time_us);
                }
            }
            PlayerMedia::CompositionPreview {
                asset,
                playhead_us,
                playing,
            } => {
                let version = Version {
                    version_id: asset.run_id.clone(),
                    render_id: asset.composition_id.clone(),
                    version_number: 0,
                    previous_version_id: None,
                    storage_path: asset.path.to_string_lossy().into_owned(),
                    sha256: asset.run_id.clone(),
                    duration_us: asset.duration_us(),
                    width: asset.width,
                    height: asset.height,
                    frame_count: ((asset.duration_us().max(0) as u128
                        * u128::from(asset.fps_num.max(1)))
                        / (1_000_000_u128 * u128::from(asset.fps_den.max(1))))
                    .min(u128::from(u64::MAX)) as u64,
                    fps_num: asset.fps_num,
                    fps_den: asset.fps_den.max(1),
                    time_base_num: 1,
                    time_base_den: 1_000_000,
                    codec: "h264".into(),
                    origin: "composition_subrender".into(),
                    artifact_id: None,
                    correction_batch_id: None,
                    created_at_ms: 0,
                };
                let requested_playing = playing;
                let playing = self.effective_playing(playing);
                let key = format!("composition-preview:{}", asset.run_id);
                let media_changed = self.current_media_key.as_deref() != Some(key.as_str());
                if media_changed {
                    self.begin_new_media(key.clone());
                }
                let seek_us = self.pending_seek_us.take().unwrap_or(playhead_us).max(0);
                let (time_us, _) = self.engine.sync_review(
                    ctx,
                    ffmpeg,
                    &version,
                    seek_us,
                    playing,
                    self.seek_generation,
                );
                self.publish_metadata(
                    &key,
                    version.duration_seconds(),
                    version.width,
                    version.height,
                );
                self.reconcile_play_state(requested_playing, playing);
                if time_us >= version.duration_us && playing {
                    self.engine.set_position(version.duration_us, false);
                    self.events.push_back(PlayerEvent::Ended {
                        media_time: version.duration_seconds(),
                        generation: self.generation,
                    });
                    self.publish_play_state(false);
                    self.push_presented(version.duration_us);
                } else {
                    self.push_presented(time_us);
                }
            }
            PlayerMedia::Composition {
                composition,
                edit_revision,
                playhead_us,
                playing,
                solo_track_id,
            } => {
                let requested_playing = playing;
                let playing = self.effective_playing(playing);
                let key = format!(
                    "composition:{}:{}:{}",
                    composition.composition_id, composition.revision, edit_revision
                );
                let media_changed = self.current_media_key.as_deref() != Some(key.as_str());
                if media_changed {
                    self.begin_new_media(key.clone());
                }
                let seek_us = self.pending_seek_us.take().unwrap_or(playhead_us).max(0);
                let (time_us, _) = self.engine.sync_composition(
                    ctx,
                    ffmpeg,
                    composition,
                    edit_revision,
                    seek_us,
                    playing,
                    solo_track_id,
                    self.seek_generation,
                );
                self.publish_metadata(
                    &key,
                    composition.duration_us() as f64 / 1_000_000.0,
                    composition.width,
                    composition.height,
                );
                self.reconcile_play_state(requested_playing, playing);
                if time_us >= composition.duration_us() && playing {
                    self.engine.set_position(composition.duration_us(), false);
                    self.events.push_back(PlayerEvent::Ended {
                        media_time: composition.duration_us() as f64 / 1_000_000.0,
                        generation: self.generation,
                    });
                    self.publish_play_state(false);
                    self.push_presented(composition.duration_us());
                } else {
                    self.push_presented(time_us);
                }
            }
        }
        if let Some(error) = self.engine.error() {
            self.error = Some(error.to_owned());
        } else {
            self.error = None;
        }
        if self.engine.is_loading() {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    fn begin_new_media(&mut self, key: String) {
        self.generation = self.generation.saturating_add(1);
        self.current_media_key = Some(key);
        self.current_playing = None;
        self.pending_playing = None;
        self.pending_seek_us = None;
        self.last_presented_us = None;
        self.last_metadata_key = None;
    }

    fn effective_playing(&mut self, requested: bool) -> bool {
        let effective = self.pending_playing.unwrap_or(requested);
        if self.pending_playing == Some(requested) {
            self.pending_playing = None;
        }
        effective
    }

    fn publish_metadata(&mut self, key: &str, duration: f64, width: u32, height: u32) {
        if self.last_metadata_key.as_deref() == Some(key) {
            return;
        }
        self.last_metadata_key = Some(key.to_owned());
        self.events.push_back(PlayerEvent::Metadata {
            duration,
            video_width: width,
            video_height: height,
            generation: self.generation,
        });
    }

    fn reconcile_play_state(&mut self, requested_playing: bool, effective_playing: bool) {
        if requested_playing != effective_playing {
            self.current_playing = Some(effective_playing);
            self.events.push_back(if effective_playing {
                PlayerEvent::Playing {
                    generation: self.generation,
                }
            } else {
                PlayerEvent::Paused {
                    generation: self.generation,
                }
            });
            return;
        }
        self.publish_play_state(effective_playing);
    }

    fn publish_play_state(&mut self, playing: bool) {
        if self.current_playing == Some(playing) {
            return;
        }
        self.current_playing = Some(playing);
        self.events.push_back(if playing {
            PlayerEvent::Playing {
                generation: self.generation,
            }
        } else {
            PlayerEvent::Paused {
                generation: self.generation,
            }
        });
    }

    fn push_presented(&mut self, time_us: i64) {
        let time_us = time_us.max(0);
        if self.last_presented_us == Some(time_us) {
            return;
        }
        self.last_presented_us = Some(time_us);
        self.events.push_back(PlayerEvent::Presented {
            media_time: time_us as f64 / 1_000_000.0,
            generation: self.generation,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{Player, PlayerEvent};

    #[test]
    fn native_player_events_keep_the_existing_workspace_event_contract() {
        let metadata: PlayerEvent = serde_json::from_str(
            r#"{"type":"metadata","duration":12.5,"videoWidth":1080,"videoHeight":1920,"generation":4}"#,
        )
        .unwrap();
        assert!(matches!(
            metadata,
            PlayerEvent::Metadata {
                duration,
                video_width: 1080,
                video_height: 1920,
                generation: 4
            } if duration == 12.5
        ));

        let frame: PlayerEvent =
            serde_json::from_str(r#"{"type":"presented","mediaTime":1.25,"generation":4}"#)
                .unwrap();
        assert!(matches!(
            frame,
            PlayerEvent::Presented {
                media_time,
                generation: 4
            } if media_time == 1.25
        ));
    }

    #[test]
    fn native_player_routes_transport_and_view_controls() {
        let mut player = Player::default();

        player.command("play", None).unwrap();
        assert_eq!(player.pending_playing, Some(true));
        player.command("pause", None).unwrap();
        assert_eq!(player.pending_playing, Some(false));
        player.command("stop", None).unwrap();
        assert_eq!(player.pending_seek_us, Some(0));

        for (name, value) in [
            ("mute", Some(1.0)),
            ("volume", Some(0.4)),
            ("actual", None),
            ("fit", None),
        ] {
            player.command(name, value).unwrap();
        }
        assert!(player.command("unknown", None).is_err());
    }

    #[test]
    fn changing_media_discards_the_previous_media_seek() {
        let mut player = Player::default();
        player.pending_seek_us = Some(8_500_000);
        player.pending_playing = Some(false);

        player.begin_new_media("ref:new-source".into());

        assert_eq!(player.pending_seek_us, None);
        assert_eq!(player.pending_playing, None);
        assert_eq!(player.current_media_key.as_deref(), Some("ref:new-source"));
    }

    #[test]
    fn reconcile_play_state_emits_paused_when_override_blocks_requested_play() {
        let mut player = super::Player::default();
        player.generation = 2;
        player.current_playing = Some(false);

        player.reconcile_play_state(true, false);

        let events = player.take_events();
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], PlayerEvent::Paused { generation: 2 }));
    }
}
