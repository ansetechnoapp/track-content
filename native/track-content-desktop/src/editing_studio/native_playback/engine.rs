use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    hash::{Hash, Hasher},
    io::{Cursor, Read},
    path::{Path, PathBuf},
    process::{Child, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant, UNIX_EPOCH},
};

use eframe::egui;

use super::{
    AUDIO_SEGMENT_DURATION_US, AsyncClipDecoder, AudioClipMix, AudioDuckingMix, AudioMeterReadout,
    AudioMixPlan, AudioOutput, AudioPlanMemoryBudget, AudioSampleSegment, AudioSegmentCache,
    AudioWindow, MAX_PREVIEW_LONG_EDGE, MotionCacheEntry, MotionCacheEvent, VideoDecodeRequest,
    preview_dimensions, preview_dimensions_capped,
};
use crate::editing_studio::image_sequencer::{
    ImageSequencerInstance, SequencerCropMode, SequencerLayout,
};
use crate::editing_studio::{
    AnimationProperty, AudioClipKind, CanvasBackgroundMode, Composition, CompositionAsset,
    GraphicClip, MediaFitMode, TextAlignment, TextAnimation, TextAnimationProperty,
    TextAnimationTarget, TextClip, Version, evaluate_property, parse_color,
};

#[path = "engine/motion_painter.rs"]
mod motion_painter;
#[path = "engine/quiz_painter.rs"]
mod quiz_painter;
#[path = "engine/vector_rig_painter.rs"]
mod vector_rig_painter;

const PREFETCH_LEAD_US: i64 = 1_500_000;
const MAX_PREVIEW_VIDEO_DECODERS: usize = 8;
const MAX_AUDIO_SEGMENT_BYTES: usize = 10 * 1024 * 1024;

#[derive(Clone)]
pub(crate) struct PreviewLayer {
    pub(crate) texture: Option<egui::TextureHandle>,
    pub(crate) fit_mode: MediaFitMode,
    canvas_background: Option<egui::Color32>,
    pub(crate) track_index: usize,
    animation: Option<PreviewAnimation>,
    flip_horizontal: bool,
    sequencer: Option<SequencerPreview>,
    ready: bool,
}

#[derive(Clone)]
struct SequencerPreview {
    layout: SequencerLayout,
    cells: Vec<SequencerPreviewCell>,
    accent: egui::Color32,
    annotation: String,
    position: usize,
    total: usize,
    progress: f32,
}

#[derive(Clone)]
struct SequencerPreviewCell {
    texture: Option<egui::TextureHandle>,
    requires_texture: bool,
    relative_rect: egui::Rect,
    fit_mode: MediaFitMode,
    label: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PreviewAnimation {
    position_x: f32,
    position_y: f32,
    scale_x: f32,
    scale_y: f32,
    rotation_degrees: f32,
    opacity: f32,
}

impl Default for PreviewAnimation {
    fn default() -> Self {
        Self {
            position_x: 0.0,
            position_y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation_degrees: 0.0,
            opacity: 1.0,
        }
    }
}

struct DecoderSlot {
    decoder: AsyncClipDecoder,
    asset_sha256: String,
    single_frame: bool,
    seek_generation: u64,
}

struct ImageLoadResult {
    asset_id: String,
    sha256: String,
    result: Result<(u32, u32, Vec<u8>), String>,
}

struct AudioPlanResult {
    signature: (String, u64, u64, Option<String>),
    window: AudioWindow,
    result: Result<AudioMixPlan, String>,
}

#[derive(Default)]
struct AudioPlanCancellation {
    cancelled: AtomicBool,
    active_child: Mutex<Option<Child>>,
}

impl AudioPlanCancellation {
    fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        self.kill_active_child();
    }

    fn attach_child(&self, mut child: Child) -> Result<(), String> {
        let Ok(mut active_child) = self.active_child.lock() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Le processus de décodage audio est indisponible.".to_owned());
        };
        if self.is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Décodage audio annulé.".to_owned());
        }
        *active_child = Some(child);
        Ok(())
    }

    fn kill_active_child(&self) {
        if let Ok(mut active_child) = self.active_child.lock()
            && let Some(child) = active_child.as_mut()
        {
            let _ = child.kill();
        }
    }

    fn take_active_child(&self) -> Result<Child, String> {
        self.active_child
            .lock()
            .map_err(|_| "Le processus de décodage audio est indisponible.".to_owned())?
            .take()
            .ok_or_else(|| "Le processus de décodage audio a disparu.".to_owned())
    }

    fn kill_and_wait(&self) {
        self.kill_active_child();
        if let Ok(mut child) = self.take_active_child() {
            let _ = child.wait();
        }
    }
}

struct MotionCacheState {
    entry: Option<MotionCacheEntry>,
    receiver: Option<mpsc::Receiver<MotionCacheEvent>>,
    cancel: Arc<AtomicBool>,
    ready: bool,
    status: String,
}

#[derive(Default)]
pub(crate) struct NativePlaybackEngine {
    audio_output: Option<AudioOutput>,
    audio_init_attempted: bool,
    master_volume: Option<f32>,
    master_muted: bool,
    monitor_mono: bool,
    monitor_dim: bool,
    review_actual_size: bool,
    audio_plan_signature: Option<(String, u64, u64, Option<String>)>,
    audio_plan_target_signature: Option<(String, u64, u64, Option<String>)>,
    audio_plan_window: Option<AudioWindow>,
    audio_plan_attempted_window: Option<AudioWindow>,
    audio_segment_cache: Arc<Mutex<AudioSegmentCache>>,
    audio_plan_rx: Option<mpsc::Receiver<AudioPlanResult>>,
    audio_plan_loading: bool,
    audio_plan_cancel: Option<Arc<AudioPlanCancellation>>,
    motion_cache: Option<MotionCacheState>,
    motion_cache_status: Option<String>,
    active_cached_composition: bool,
    ffmpeg: Option<PathBuf>,
    media_signature: Option<(String, u64, u64, Option<String>, u64)>,
    asset_metadata_signature: Option<u64>,
    asset_signature_checked_at: Option<Instant>,
    video_decoders: HashMap<String, DecoderSlot>,
    video_textures: HashMap<String, egui::TextureHandle>,
    image_textures: HashMap<String, egui::TextureHandle>,
    video_blur_textures: HashMap<String, egui::TextureHandle>,
    image_dimensions: HashMap<String, (u32, u32)>,
    image_loads: HashMap<String, mpsc::Receiver<ImageLoadResult>>,
    preview_layers: Vec<PreviewLayer>,
    current_time_us: i64,
    current_playing: bool,
    current_media_signature: Option<String>,
    seek_generation: u64,
    fallback_started_at: Option<Instant>,
    fallback_base_us: i64,
    audio_error: Option<String>,
    error: Option<String>,
    last_frame_ready: bool,
}

impl NativePlaybackEngine {
    pub(crate) fn current_time_us(&mut self) -> i64 {
        if self.current_playing {
            if let Some(audio) = &self.audio_output {
                self.current_time_us = audio.current_time_us();
            } else if let Some(started_at) = self.fallback_started_at {
                self.current_time_us = self
                    .fallback_base_us
                    .saturating_add(started_at.elapsed().as_micros().min(i64::MAX as u128) as i64);
            }
        }
        self.current_time_us.max(0)
    }

    pub(crate) fn is_loading(&self) -> bool {
        if self.audio_error.is_some() || self.error.is_some() {
            return false;
        }
        (self.audio_plan_loading
            && !self
                .audio_plan_window
                .is_some_and(|window| window.contains(self.current_time_us)))
            || !self.last_frame_ready
    }

    pub(crate) fn error(&self) -> Option<&str> {
        self.audio_error.as_deref().or(self.error.as_deref())
    }

    pub(crate) fn set_master_volume(&mut self, volume: f32) {
        self.master_volume = Some(volume.clamp(0.0, 1.0));
        self.apply_master_gain();
    }

    /// Niveau d'écoute courant : la console doit montrer ce que le moteur applique,
    /// pas un curseur qui repart à zéro à chaque frame.
    pub(crate) fn master_volume(&self) -> f32 {
        self.master_volume.unwrap_or(1.0)
    }

    pub(crate) fn set_master_muted(&mut self, muted: bool) {
        self.master_muted = muted;
        self.apply_master_gain();
    }

    pub(crate) fn master_muted(&self) -> bool {
        self.master_muted
    }

    pub(crate) fn set_review_actual_size(&mut self, actual_size: bool) {
        self.review_actual_size = actual_size;
    }

    fn apply_master_gain(&self) {
        if let Some(audio) = &self.audio_output {
            audio.set_master_gain(if self.master_muted {
                0.0
            } else {
                self.master_volume.unwrap_or(1.0)
            });
        }
    }

    /// Écoute en mono : addition des deux canaux, ce que rend un téléphone ou
    /// une enceinte unique. Ne change rien à la mesure, qui reste stéréo.
    pub(crate) fn set_monitor_mono(&mut self, enabled: bool) {
        self.monitor_mono = enabled;
        self.apply_monitor_settings();
    }

    /// État courant de l’écoute mono, pour que la capsule de l’interface montre
    /// ce que le moteur fait vraiment.
    pub(crate) fn monitor_mono_enabled(&self) -> bool {
        self.monitor_mono
    }

    /// Écoute atténuée de 12 dB pour juger l'équilibre à bas volume.
    pub(crate) fn set_monitor_dim(&mut self, enabled: bool) {
        self.monitor_dim = enabled;
        self.apply_monitor_settings();
    }

    pub(crate) fn monitor_dim_enabled(&self) -> bool {
        self.monitor_dim
    }

    fn apply_monitor_settings(&self) {
        if let Some(audio) = &self.audio_output {
            audio.set_monitor_mono(self.monitor_mono);
            audio.set_monitor_dim(self.monitor_dim);
        }
    }

    /// Mesure live du mix. [`AudioMeterReadout::Unavailable`] quand la sortie
    /// audio n'existe pas encore : l'interface doit afficher « pas de mesure »,
    /// jamais un faux -120.
    pub(crate) fn meter_readout(&self) -> AudioMeterReadout {
        self.audio_output
            .as_ref()
            .map(AudioOutput::meter_snapshot)
            .unwrap_or_default()
    }

    fn poll_audio_output_error(&mut self) {
        if let Some(error) = self.audio_output.as_ref().and_then(AudioOutput::take_error) {
            self.audio_error = Some(error);
        }
    }

    pub(crate) fn motion_cache_status(&self) -> Option<&str> {
        self.motion_cache_status.as_deref()
    }

    pub(crate) fn set_position(&mut self, time_us: i64, playing: bool) {
        let time_us = time_us.max(0);
        self.fallback_base_us = time_us;
        self.fallback_started_at = playing.then(Instant::now);
        self.current_time_us = time_us;
        self.current_playing = playing;
        if let Some(audio) = &self.audio_output {
            audio.set_position(time_us, playing);
        }
    }

    pub(crate) fn pause_at_current_time(&mut self) -> i64 {
        let time_us = self.current_time_us();
        if let Some(audio) = &self.audio_output {
            audio.set_position(time_us, false);
        }
        self.fallback_base_us = time_us;
        self.fallback_started_at = None;
        self.current_time_us = time_us;
        self.current_playing = false;
        time_us
    }

    pub(crate) fn clear_active_media(&mut self) {
        self.pause_at_current_time();
        self.media_signature = None;
        self.current_media_signature = None;
        self.cancel_motion_cache();
        self.active_cached_composition = false;
        self.set_audio_plan_target(None);
        self.video_decoders.clear();
        self.video_textures.clear();
        self.video_blur_textures.clear();
        self.preview_layers.clear();
        self.last_frame_ready = false;
        self.error = None;
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn sync_composition(
        &mut self,
        ctx: &egui::Context,
        ffmpeg: Option<&Path>,
        composition: &Composition,
        edit_revision: u64,
        playhead_us: i64,
        playing: bool,
        solo_track_id: Option<&str>,
        seek_generation: u64,
    ) -> (i64, bool) {
        self.update_ffmpeg(ffmpeg);
        if self
            .asset_signature_checked_at
            .is_none_or(|checked_at| checked_at.elapsed() >= Duration::from_secs(1))
        {
            self.asset_metadata_signature = Some(asset_metadata_fingerprint(composition));
            self.asset_signature_checked_at = Some(Instant::now());
        }
        let media_signature = (
            composition.composition_id.clone(),
            composition.revision,
            edit_revision,
            solo_track_id.map(str::to_owned),
            self.asset_metadata_signature.unwrap_or_default(),
        );
        let signature_changed = self.media_signature.as_ref() != Some(&media_signature);
        if signature_changed {
            self.video_decoders.clear();
            self.video_textures.clear();
            self.video_blur_textures.clear();
            self.preview_layers.clear();
            self.media_signature = Some(media_signature.clone());
            self.last_frame_ready = false;
            self.error = None;
            self.cancel_motion_cache();
            self.active_cached_composition = false;
            self.start_motion_cache(composition, edit_revision, solo_track_id);
        }
        self.poll_motion_cache(ctx);

        if self.audio_output.is_none() && !self.audio_init_attempted {
            self.audio_init_attempted = true;
            match AudioOutput::new() {
                Ok(output) => {
                    output.set_position(playhead_us, false);
                    output.set_master_gain(if self.master_muted {
                        0.0
                    } else {
                        self.master_volume.unwrap_or(1.0)
                    });
                    self.audio_output = Some(output);
                    self.apply_monitor_settings();
                    self.audio_error = None;
                }
                Err(error) => self.audio_error = Some(error),
            }
        }

        let solo = solo_track_id.map(str::to_owned);
        let cached_motion = self
            .motion_cache
            .as_ref()
            .filter(|cache| cache.ready)
            .and_then(|cache| cache.entry.as_ref());
        let cached_motion_key = cached_motion.map(|entry| entry.key().to_owned());
        let cached_motion_path = cached_motion.map(|entry| entry.output_path().to_path_buf());
        let cached_motion_range = cached_motion.map(|entry| entry.render_range());
        let audio_signature = (
            composition.composition_id.clone(),
            composition.revision,
            edit_revision,
            solo.clone(),
        );
        self.set_audio_plan_target(Some(audio_signature.clone()));
        self.cancel_audio_plan_if_window_missed(playhead_us);
        let current_window_needs_prefetch = self
            .audio_plan_window
            .is_none_or(|window| window.needs_prefetch(playhead_us));
        let attempted_window_allows_retry = self.audio_plan_attempted_window.is_none_or(|window| {
            !window.contains(playhead_us) || window.needs_prefetch(playhead_us)
        });
        if (self.audio_plan_signature.as_ref() != Some(&audio_signature)
            || (current_window_needs_prefetch && attempted_window_allows_retry))
            && !self.audio_plan_loading
            && let Some(ffmpeg) = self.ffmpeg.clone()
        {
            self.start_audio_plan(
                ffmpeg,
                composition,
                audio_signature.clone(),
                solo_track_id,
                playhead_us,
                self.audio_segment_cache.clone(),
            );
        }
        self.poll_audio_plan();
        self.poll_audio_output_error();

        let seek_changed = seek_generation != self.seek_generation;
        let target_time_us = if signature_changed {
            playhead_us.max(0)
        } else if let Some(audio) = &self.audio_output {
            if self.current_playing && !playing {
                audio.current_time_us()
            } else {
                playhead_us.max(0)
            }
        } else if self.current_playing && !playing {
            self.current_time_us()
        } else {
            playhead_us.max(0)
        };
        let audio_window_covers_target = self
            .audio_plan_window
            .is_some_and(|window| window.contains(target_time_us));
        let clock_playing = playing && (!self.audio_plan_loading || audio_window_covers_target);
        let playback_state_changed = signature_changed || self.current_playing != clock_playing;
        if playback_state_changed {
            self.fallback_base_us = target_time_us;
            self.fallback_started_at = clock_playing.then(Instant::now);
            if let Some(audio) = &self.audio_output {
                audio.set_position(target_time_us, clock_playing);
                // Reprendre la lecture ouvre un nouveau passage mesuré ; une
                // simple pause laisse au contraire l'intégrée déjà lue en place.
                if clock_playing && !self.current_playing {
                    audio.reset_meter();
                }
            }
            self.current_playing = clock_playing;
        } else if seek_changed {
            self.fallback_base_us = playhead_us.max(0);
            self.fallback_started_at = clock_playing.then(Instant::now);
            if let Some(audio) = &self.audio_output {
                audio.set_position(playhead_us, clock_playing);
                // L'intégrée et la crête vraie décrivent ce qui vient d'être
                // écouté : déplacer la tête de lecture change de passage.
                audio.reset_meter();
            }
        }
        self.seek_generation = seek_generation;
        self.current_media_signature = Some(format!(
            "{}:{}:{}",
            composition.composition_id, composition.revision, edit_revision
        ));
        self.current_time_us = if playback_state_changed || seek_changed {
            target_time_us
        } else if clock_playing {
            self.current_time_us()
        } else {
            playhead_us.max(0)
        };
        let render_time_us = self.current_time_us();

        // Quiz overlays remain painted above a cached motion frame. Load their
        // clue images before the cache fast path can return early.
        self.poll_image_loads(ctx, composition);
        self.prepare_images(ctx, composition, render_time_us, playing, solo_track_id);

        if let (Some(cache_key), Some(cache_path), Some((cache_start_us, cache_end_us))) = (
            cached_motion_key.as_deref(),
            cached_motion_path.as_deref(),
            cached_motion_range,
        ) && render_time_us >= cache_start_us
            && render_time_us < cache_end_us
        {
            if !self.active_cached_composition {
                self.preview_layers.clear();
                self.active_cached_composition = true;
                self.last_frame_ready = false;
            }
            self.sync_cached_motion_preview(
                ctx,
                composition,
                cache_key,
                cache_path,
                render_time_us,
                cache_start_us,
                cache_end_us,
                playing,
                seek_generation,
                signature_changed || seek_changed,
            );
            let blur_video_ids = composition
                .quiz_clips
                .iter()
                .filter(|clip| {
                    !composition.clip_is_disabled(&clip.clip_id)
                        && clip.start_us <= render_time_us
                        && render_time_us < clip.start_us.saturating_add(clip.duration_us)
                        && composition.canvas_background_mode(&clip.clip_id)
                            == CanvasBackgroundMode::Blur
                })
                .filter_map(|clip| {
                    lower_video_for_quiz(composition, clip, render_time_us, solo_track_id)
                        .map(|video| video.clip_id.clone())
                })
                .collect::<HashSet<_>>();
            if !blur_video_ids.is_empty() {
                self.prepare_video_decoders(
                    composition,
                    render_time_us,
                    playing,
                    seek_generation,
                    solo_track_id,
                    Some(&blur_video_ids),
                );
                self.poll_video_frames(ctx, render_time_us);
            }
            return (self.current_time_us(), self.is_loading());
        }
        if self.active_cached_composition {
            self.video_decoders.clear();
            self.video_textures.clear();
            self.video_blur_textures.clear();
            self.preview_layers.clear();
            self.active_cached_composition = false;
            self.last_frame_ready = false;
        }

        self.prepare_video_decoders(
            composition,
            render_time_us,
            playing,
            seek_generation,
            solo_track_id,
            None,
        );
        self.poll_video_frames(ctx, render_time_us);
        self.compose_preview_layers(composition, render_time_us, solo_track_id);
        let has_visual_at_time = composition.video_clips.iter().any(|clip| {
            clip.start_us <= render_time_us
                && render_time_us < clip.start_us.saturating_add(clip.duration_us)
                && clip_renders(composition, &clip.clip_id, &clip.track_id, solo_track_id)
        }) || composition.image_clips.iter().any(|clip| {
            clip.start_us <= render_time_us
                && render_time_us < clip.start_us.saturating_add(clip.duration_us)
                && clip_renders(composition, &clip.clip_id, &clip.track_id, solo_track_id)
        }) || composition.image_sequencers.iter().any(|instance| {
            instance.start_us <= render_time_us
                && render_time_us < instance.start_us.saturating_add(instance.duration_us)
                && clip_renders(
                    composition,
                    &instance.instance_id,
                    &instance.track_id,
                    solo_track_id,
                )
        });
        if !has_visual_at_time
            || (!self.preview_layers.is_empty()
                && self.preview_layers.iter().all(|layer| layer.ready))
        {
            self.last_frame_ready = true;
        } else if self.preview_layers.iter().any(|layer| !layer.ready) {
            self.last_frame_ready = false;
        } else if self.image_loads.is_empty() && self.video_decoders.is_empty() {
            // Nothing is pending or loading, mark frame as ready (or show error if one was set)
            // so we don't stay stuck on "Préparation…" forever
            self.last_frame_ready = true;
        }
        (self.current_time_us(), self.is_loading())
    }

    fn ensure_decoder(
        &mut self,
        clip_id: String,
        asset_sha256: String,
        request: VideoDecodeRequest,
        single_frame: bool,
        seek_generation: u64,
        force: bool,
    ) {
        let matches = self.video_decoders.get(&clip_id).is_some_and(|slot| {
            slot.asset_sha256 == asset_sha256
                && slot.single_frame == single_frame
                && slot.seek_generation == seek_generation
        });
        if matches && !force {
            return;
        }
        match AsyncClipDecoder::spawn(clip_id.clone(), request) {
            Ok(decoder) => {
                self.video_decoders.insert(
                    clip_id,
                    DecoderSlot {
                        decoder,
                        asset_sha256,
                        single_frame,
                        seek_generation,
                    },
                );
                self.last_frame_ready = false;
            }
            Err(error) => self.error = Some(error),
        }
    }

    pub(crate) fn sync_review(
        &mut self,
        ctx: &egui::Context,
        ffmpeg: Option<&Path>,
        version: &Version,
        playhead_us: i64,
        playing: bool,
        seek_generation: u64,
    ) -> (i64, bool) {
        let signature = format!("review:{}:{}", version.version_id, version.sha256);
        let audio_signature = review_audio_plan_signature(&version.version_id, &version.sha256);
        self.sync_single_video_file(
            ctx,
            ffmpeg,
            signature,
            audio_signature,
            "review",
            Path::new(&version.storage_path),
            version.duration_us,
            version.width,
            version.height,
            version.fps_num,
            version.fps_den,
            playhead_us,
            playing,
            seek_generation,
            MAX_PREVIEW_LONG_EDGE,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn sync_reference_file(
        &mut self,
        ctx: &egui::Context,
        ffmpeg: Option<&Path>,
        slot_id: &str,
        storage_path: &Path,
        sha256: &str,
        duration_us: i64,
        width: u32,
        height: u32,
        fps_num: u32,
        fps_den: u32,
        playhead_us: i64,
        playing: bool,
        seek_generation: u64,
        max_preview_long_edge: u32,
    ) -> (i64, bool) {
        self.sync_single_video_file(
            ctx,
            ffmpeg,
            format!("ref:{slot_id}:{sha256}"),
            review_audio_plan_signature(slot_id, sha256),
            "reference",
            storage_path,
            duration_us,
            width,
            height,
            fps_num,
            fps_den,
            playhead_us,
            playing,
            seek_generation,
            max_preview_long_edge,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn sync_single_video_file(
        &mut self,
        ctx: &egui::Context,
        ffmpeg: Option<&Path>,
        signature: String,
        audio_signature: (String, u64, u64, Option<String>),
        decoder_id: &str,
        storage_path: &Path,
        duration_us: i64,
        width: u32,
        height: u32,
        fps_num: u32,
        fps_den: u32,
        playhead_us: i64,
        playing: bool,
        seek_generation: u64,
        max_preview_long_edge: u32,
    ) -> (i64, bool) {
        self.update_ffmpeg(ffmpeg);
        let changed = self.current_media_signature.as_deref() != Some(signature.as_str());
        if changed {
            self.video_decoders.clear();
            self.video_textures.clear();
            self.video_blur_textures.clear();
            self.preview_layers.clear();
            self.media_signature = None;
            self.current_media_signature = Some(signature.clone());
            self.last_frame_ready = false;
            self.error = None;
            self.cancel_motion_cache();
            self.active_cached_composition = false;
        }
        let audio_enabled = !self.master_muted || self.audio_output.is_some();
        if audio_enabled {
            if self.audio_output.is_none() && !self.audio_init_attempted {
                self.audio_init_attempted = true;
                match AudioOutput::new() {
                    Ok(output) => {
                        output.set_master_gain(if self.master_muted {
                            0.0
                        } else {
                            self.master_volume.unwrap_or(1.0)
                        });
                        self.audio_output = Some(output);
                        self.apply_monitor_settings();
                        self.audio_error = None;
                    }
                    Err(error) => self.audio_error = Some(error),
                }
            }
            self.set_audio_plan_target(Some(audio_signature.clone()));
            self.cancel_audio_plan_if_window_missed(playhead_us);
            let current_window_needs_prefetch = self
                .audio_plan_window
                .is_none_or(|window| window.needs_prefetch(playhead_us));
            let attempted_window_allows_retry =
                self.audio_plan_attempted_window.is_none_or(|window| {
                    !window.contains(playhead_us) || window.needs_prefetch(playhead_us)
                });
            if (self.audio_plan_signature.as_ref() != Some(&audio_signature)
                || (current_window_needs_prefetch && attempted_window_allows_retry))
                && !self.audio_plan_loading
                && let Some(ffmpeg) = self.ffmpeg.clone()
            {
                self.start_review_audio_plan(
                    ffmpeg,
                    storage_path.to_path_buf(),
                    duration_us,
                    playhead_us,
                    audio_signature,
                    self.audio_segment_cache.clone(),
                );
            }
        } else {
            self.set_audio_plan_target(None);
        }
        self.poll_audio_plan();
        self.poll_audio_output_error();
        let audio_window_covers_target = self
            .audio_plan_window
            .is_some_and(|window| window.contains(playhead_us));
        let clock_playing =
            playing && (!audio_enabled || !self.audio_plan_loading || audio_window_covers_target);
        if changed
            || self.current_playing != clock_playing
            || seek_generation != self.seek_generation
        {
            let time_us = if self.current_playing && !clock_playing && !changed {
                self.current_time_us()
            } else {
                playhead_us.max(0)
            };
            self.fallback_base_us = time_us;
            self.fallback_started_at = clock_playing.then(Instant::now);
            if let Some(audio) = &self.audio_output {
                audio.set_position(time_us, clock_playing);
            }
            self.current_time_us = time_us;
            self.current_playing = clock_playing;
            self.seek_generation = seek_generation;
        } else if clock_playing {
            self.current_time_us = self.current_time_us();
        } else {
            self.current_time_us = playhead_us.max(0);
        }
        let render_time_us = self.current_time_us();

        if let Some(ffmpeg_path) = self.ffmpeg.clone() {
            let (preview_width, preview_height) =
                preview_dimensions_capped(width, height, max_preview_long_edge);
            let request = VideoDecodeRequest {
                ffmpeg: ffmpeg_path,
                asset_path: storage_path.to_path_buf(),
                source_in_us: render_time_us,
                start_timeline_us: render_time_us,
                duration_us: duration_us.saturating_sub(render_time_us).max(1),
                playback_rate: 1.0,
                fps_num: fps_num.max(1),
                fps_den: fps_den.max(1),
                width: preview_width,
                height: preview_height,
                realtime: playing,
                single_frame: !playing,
                subtle_look: false,
            };
            self.ensure_decoder(
                decoder_id.to_owned(),
                signature.clone(),
                request,
                !playing,
                seek_generation,
                changed,
            );
            self.poll_video_frames(ctx, render_time_us);
            if let Some(texture) = self.video_textures.get(decoder_id) {
                self.preview_layers = vec![PreviewLayer {
                    texture: Some(texture.clone()),
                    fit_mode: MediaFitMode::Contain,
                    canvas_background: None,
                    track_index: 0,
                    animation: None,
                    flip_horizontal: false,
                    sequencer: None,
                    ready: true,
                }];
                self.last_frame_ready = true;
            }
        } else {
            self.error = Some("FFmpeg n’est pas disponible pour le lecteur natif.".to_owned());
        }
        (self.current_time_us(), self.is_loading())
    }

    pub(crate) fn paint_composition(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        composition: &Composition,
        time_us: i64,
        solo_track_id: Option<&str>,
    ) {
        let clip_painter = painter.with_clip_rect(rect);
        let mut layers = self.preview_layers.clone();
        layers.sort_by_key(|layer| layer.track_index);
        enum PaintItem<'a> {
            Texture(&'a PreviewLayer),
            Text(&'a crate::editing_studio::TextClip),
            Graphic(&'a GraphicClip),
            Quiz(&'a crate::editing_studio::QuizClip),
        }
        let mut items = layers
            .iter()
            .map(|layer| (layer.track_index, 0u8, PaintItem::Texture(layer)))
            .chain(
                composition
                    .text_clips
                    .iter()
                    .filter(|clip| {
                        clip.start_us <= time_us
                            && time_us < clip.start_us.saturating_add(clip.duration_us)
                            && clip_renders(
                                composition,
                                &clip.clip_id,
                                &clip.track_id,
                                solo_track_id,
                            )
                    })
                    .map(|clip| {
                        (
                            composition.track_index(&clip.track_id).unwrap_or_default(),
                            1u8,
                            PaintItem::Text(clip),
                        )
                    }),
            )
            .chain(
                composition
                    .graphic_clips
                    .iter()
                    .filter(|clip| {
                        clip.start_us <= time_us
                            && time_us < clip.start_us.saturating_add(clip.duration_us)
                            && clip_renders(
                                composition,
                                &clip.clip_id,
                                &clip.track_id,
                                solo_track_id,
                            )
                    })
                    .map(|clip| {
                        (
                            composition.track_index(&clip.track_id).unwrap_or_default(),
                            2u8,
                            PaintItem::Graphic(clip),
                        )
                    }),
            )
            .chain(
                composition
                    .quiz_clips
                    .iter()
                    .filter(|clip| {
                        clip.start_us <= time_us
                            && time_us < clip.start_us.saturating_add(clip.duration_us)
                            && clip_renders(
                                composition,
                                &clip.clip_id,
                                &clip.track_id,
                                solo_track_id,
                            )
                    })
                    .map(|clip| {
                        (
                            composition.track_index(&clip.track_id).unwrap_or_default(),
                            3u8,
                            PaintItem::Quiz(clip),
                        )
                    }),
            )
            .collect::<Vec<_>>();
        items.sort_by_key(|(track_index, kind, _)| (*track_index, *kind));
        let code_motion_cache_covers_time = self.cached_motion_covers(time_us);
        for (_, _, item) in items {
            match item {
                PaintItem::Texture(layer) => paint_preview_layer(&clip_painter, rect, layer),
                PaintItem::Text(clip) => paint_text_clip(
                    &clip_painter,
                    rect,
                    composition,
                    time_us,
                    clip,
                    true,
                    code_motion_cache_covers_time,
                ),
                PaintItem::Graphic(clip) => {
                    let motion_layer = clip.as_motion_layer();
                    paint_text_clip(
                        &clip_painter,
                        rect,
                        composition,
                        time_us,
                        &motion_layer,
                        false,
                        code_motion_cache_covers_time,
                    );
                }
                PaintItem::Quiz(clip) => quiz_painter::paint_quiz_clip(
                    &clip_painter,
                    rect,
                    composition,
                    time_us,
                    clip,
                    clip.clue_asset_id
                        .as_deref()
                        .and_then(|asset_id| self.image_textures.get(asset_id)),
                    lower_video_for_quiz(composition, clip, time_us, solo_track_id)
                        .and_then(|video| self.video_blur_textures.get(&video.clip_id))
                        .or_else(|| {
                            self.active_cached_composition
                                .then(|| self.video_blur_textures.get("motion-cache"))
                                .flatten()
                        }),
                ),
            }
        }
    }

    pub(crate) fn paint_review(&self, painter: &egui::Painter, rect: egui::Rect) {
        let clip_painter = painter.with_clip_rect(rect);
        for layer in &self.preview_layers {
            if self.review_actual_size && layer.sequencer.is_none() {
                if let Some(color) = layer.canvas_background {
                    clip_painter.rect_filled(rect, 0.0, color);
                }
                if let Some(texture) = layer.texture.as_ref() {
                    paint_texture_actual(&clip_painter, rect, texture);
                }
            } else {
                paint_preview_layer(&clip_painter, rect, layer);
            }
        }
    }

    pub(crate) fn capture_composition_frame_png(
        &self,
        composition: &Composition,
        timestamp_us: i64,
    ) -> Result<mpsc::Receiver<Result<Vec<u8>, String>>, String> {
        let ffmpeg = self
            .ffmpeg
            .clone()
            .ok_or_else(|| "FFmpeg n’est pas disponible pour capturer une image.".to_owned())?;
        if self.active_cached_composition
            && let Some(entry) = self
                .motion_cache
                .as_ref()
                .filter(|cache| cache.ready)
                .and_then(|cache| cache.entry.as_ref())
            && let (cache_start_us, cache_end_us) = entry.render_range()
            && timestamp_us >= cache_start_us
            && timestamp_us < cache_end_us
        {
            let path = entry.output_path().to_path_buf();
            let (tx, rx) = mpsc::channel();
            thread::Builder::new()
                .name("studio-motion-cache-frame-capture".into())
                .spawn(move || {
                    let result = crate::system_command::background_command(&ffmpeg)
                        .arg("-hide_banner")
                        .arg("-loglevel")
                        .arg("error")
                        .arg("-ss")
                        .arg(seconds_arg(timestamp_us.saturating_sub(cache_start_us)))
                        .arg("-i")
                        .arg(path)
                        .arg("-frames:v")
                        .arg("1")
                        .arg("-f")
                        .arg("image2pipe")
                        .arg("-vcodec")
                        .arg("png")
                        .arg("pipe:1")
                        .stdin(Stdio::null())
                        .stderr(Stdio::piped())
                        .output()
                        .map_err(|error| format!("Capture FFmpeg impossible : {error}"))
                        .and_then(|output| {
                            if output.status.success() && !output.stdout.is_empty() {
                                Ok(output.stdout)
                            } else {
                                Err(format!(
                                    "Échec de capture du cache motion : {}",
                                    String::from_utf8_lossy(&output.stderr).trim()
                                ))
                            }
                        });
                    let _ = tx.send(result);
                })
                .map_err(|error| format!("Impossible de démarrer la capture : {error}"))?;
            return Ok(rx);
        }
        let video = select_top_video(composition, timestamp_us);
        let image = select_top_image(composition, timestamp_us)
            .and_then(|clip| composition.asset(&clip.asset_id).map(|asset| (clip, asset)));
        let image_is_top = image.is_some_and(|(image_clip, _)| {
            video.is_none_or(|(video_clip, _)| {
                composition
                    .track_index(&image_clip.track_id)
                    .unwrap_or_default()
                    > composition
                        .track_index(&video_clip.track_id)
                        .unwrap_or_default()
            })
        });
        let selected = if image_is_top {
            image.map(|(_, asset)| (PathBuf::from(&asset.path), None))
        } else {
            video.map(|(clip, asset)| {
                (
                    PathBuf::from(&asset.path),
                    Some(clip.source_in_us.saturating_add(
                        ((timestamp_us.saturating_sub(clip.start_us).max(0) as f64)
                            * composition.video_playback_rate(&clip.clip_id))
                            as i64,
                    )),
                )
            })
        };
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("studio-native-frame-capture".into())
            .spawn(move || {
                let result = (|| -> Result<Vec<u8>, String> {
                    let Some((path, source_time_us)) = selected else {
                        return Err(
                            "Aucune image vidéo ou fixe n’est présente à cet instant.".to_owned()
                        );
                    };
                    let resolved_path = crate::project_media_paths::resolve_existing_media_path(
                        &path.to_string_lossy(),
                    );
                    if !resolved_path.is_file() {
                        return Err(format!(
                            "Le média du montage est introuvable : {}",
                            path.display()
                        ));
                    }
                    if let Some(source_time_us) = source_time_us {
                        let output = crate::system_command::background_command(&ffmpeg)
                            .arg("-hide_banner")
                            .arg("-loglevel")
                            .arg("error")
                            .arg("-ss")
                            .arg(seconds_arg(source_time_us))
                            .arg("-i")
                            .arg(&resolved_path)
                            .arg("-frames:v")
                            .arg("1")
                            .arg("-f")
                            .arg("image2pipe")
                            .arg("-vcodec")
                            .arg("png")
                            .arg("pipe:1")
                            .stdin(Stdio::null())
                            .stderr(Stdio::piped())
                            .output()
                            .map_err(|error| format!("Capture FFmpeg impossible : {error}"))?;
                        if !output.status.success() {
                            let stderr = String::from_utf8_lossy(&output.stderr);
                            return Err(format!("Échec de capture FFmpeg : {}", stderr.trim()));
                        }
                        if output.stdout.is_empty() {
                            return Err(format!(
                                "Aucune image décodable à cet instant dans {}.",
                                resolved_path.display()
                            ));
                        }
                        return Ok(output.stdout);
                    }
                    image::open(&resolved_path)
                        .map_err(|error| format!("Impossible d’ouvrir l’image : {error}"))
                        .and_then(|image| {
                            let mut output = Cursor::new(Vec::new());
                            image
                                .write_to(&mut output, image::ImageFormat::Png)
                                .map_err(|error| {
                                    format!("Impossible d’encoder l’image : {error}")
                                })?;
                            Ok(output.into_inner())
                        })
                })();
                let _ = tx.send(result);
            })
            .map_err(|error| format!("Impossible de démarrer la capture : {error}"))?;
        Ok(rx)
    }

    fn cancel_motion_cache(&mut self) {
        if let Some(cache) = self.motion_cache.take() {
            cache.cancel.store(true, Ordering::Release);
        }
        self.motion_cache_status = None;
    }

    fn cached_motion_covers(&self, time_us: i64) -> bool {
        self.active_cached_composition
            && self.last_frame_ready
            && self.error.is_none()
            && self.motion_cache.as_ref().is_some_and(|cache| {
                cache.ready
                    && cache.entry.as_ref().is_some_and(|entry| {
                        let (start_us, end_us) = entry.render_range();
                        start_us <= time_us && time_us < end_us
                    })
            })
    }

    fn start_motion_cache(
        &mut self,
        composition: &Composition,
        edit_revision: u64,
        solo_track_id: Option<&str>,
    ) {
        if !super::motion_cache::composition_needs_motion_cache(composition, solo_track_id) {
            return;
        }
        match MotionCacheEntry::start_for_composition(
            composition.clone(),
            edit_revision,
            solo_track_id.map(str::to_owned),
        ) {
            Ok((receiver, cancel)) => {
                let status = "Préparation du cache motion…".to_owned();
                self.motion_cache_status = Some(status.clone());
                self.motion_cache = Some(MotionCacheState {
                    entry: None,
                    receiver: Some(receiver),
                    cancel,
                    ready: false,
                    status,
                });
            }
            Err(error) => {
                self.motion_cache_status = Some(format!("Cache motion indisponible : {error}"));
            }
        }
    }

    fn poll_motion_cache(&mut self, ctx: &egui::Context) {
        let mut events = Vec::new();
        if let Some(cache) = self.motion_cache.as_ref()
            && let Some(receiver) = cache.receiver.as_ref()
        {
            while let Ok(event) = receiver.try_recv() {
                events.push(event);
            }
        }
        for event in events {
            match event {
                MotionCacheEvent::Prepared(entry) => {
                    if let Some(cache) = self.motion_cache.as_mut() {
                        cache.entry = Some(entry);
                        cache.status = "Vérification du cache motion…".to_owned();
                    }
                    self.motion_cache_status = Some("Vérification du cache motion…".to_owned());
                }
                MotionCacheEvent::Progress(status) => {
                    self.motion_cache_status = Some(status.clone());
                    if let Some(cache) = self.motion_cache.as_mut() {
                        cache.status = status;
                    }
                    ctx.request_repaint_after(std::time::Duration::from_millis(250));
                }
                MotionCacheEvent::Finished(Ok(())) => {
                    let has_entry = if let Some(cache) = self.motion_cache.as_mut() {
                        cache.receiver = None;
                        cache.ready = cache.entry.is_some();
                        cache.entry.is_some()
                    } else {
                        false
                    };
                    if !has_entry {
                        self.motion_cache = None;
                    }
                    self.motion_cache_status = None;
                    ctx.request_repaint();
                }
                MotionCacheEvent::Finished(Err(error)) => {
                    let status = format!("Cache motion indisponible : {error}");
                    if let Some(cache) = self.motion_cache.as_mut() {
                        cache.receiver = None;
                        cache.status = status.clone();
                    }
                    self.motion_cache_status = Some(status);
                    ctx.request_repaint();
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn sync_cached_motion_preview(
        &mut self,
        ctx: &egui::Context,
        composition: &Composition,
        cache_key: &str,
        cache_path: &Path,
        time_us: i64,
        cache_start_us: i64,
        cache_end_us: i64,
        playing: bool,
        seek_generation: u64,
        force: bool,
    ) {
        let Some(ffmpeg) = self.ffmpeg.clone() else {
            self.error = Some("FFmpeg n’est pas disponible pour lire le cache motion.".to_owned());
            return;
        };
        let (width, height) = preview_dimensions(composition.width, composition.height);
        let request = VideoDecodeRequest {
            ffmpeg,
            asset_path: cache_path.to_path_buf(),
            source_in_us: time_us.saturating_sub(cache_start_us),
            start_timeline_us: time_us,
            duration_us: cache_end_us.saturating_sub(time_us).max(1),
            playback_rate: 1.0,
            fps_num: composition.fps_num.max(1),
            fps_den: composition.fps_den.max(1),
            width,
            height,
            realtime: playing,
            single_frame: !playing,
            subtle_look: false,
        };
        self.ensure_decoder(
            "motion-cache".to_owned(),
            cache_key.to_owned(),
            request,
            !playing,
            seek_generation,
            force,
        );
        self.poll_video_frames(ctx, time_us);
        if let Some(texture) = self.video_textures.get("motion-cache") {
            self.preview_layers = vec![PreviewLayer {
                texture: Some(texture.clone()),
                fit_mode: MediaFitMode::Contain,
                canvas_background: None,
                track_index: 0,
                animation: None,
                flip_horizontal: false,
                sequencer: None,
                ready: true,
            }];
            self.last_frame_ready = true;
        }
    }

    fn update_ffmpeg(&mut self, ffmpeg: Option<&Path>) {
        let next = ffmpeg.map(Path::to_path_buf);
        if self.ffmpeg != next {
            self.ffmpeg = next;
            self.set_audio_plan_target(None);
            self.cancel_motion_cache();
            self.video_decoders.clear();
            self.video_textures.clear();
            self.video_blur_textures.clear();
            self.media_signature = None;
            self.last_frame_ready = false;
        }
    }

    fn set_audio_plan_target(&mut self, target: Option<(String, u64, u64, Option<String>)>) {
        if self.audio_plan_target_signature == target {
            return;
        }
        self.audio_plan_target_signature = target;
        let had_active_plan = self.audio_plan_signature.is_some() || self.audio_plan_loading;
        self.cancel_audio_plan_worker();
        self.audio_plan_window = None;
        self.audio_plan_attempted_window = None;
        if had_active_plan && let Some(audio) = &self.audio_output {
            audio.set_plan(Arc::new(AudioMixPlan::default()));
        }
        self.audio_plan_signature = None;
    }

    fn cancel_audio_plan_worker(&mut self) {
        if let Some(cancel) = self.audio_plan_cancel.take() {
            cancel.cancel();
        }
        self.audio_plan_rx = None;
        self.audio_plan_loading = false;
        self.audio_plan_attempted_window = None;
    }

    fn cancel_audio_plan_if_window_missed(&mut self, time_us: i64) {
        if self.audio_plan_loading
            && self
                .audio_plan_attempted_window
                .is_none_or(|window| !window.contains(time_us))
        {
            self.cancel_audio_plan_worker();
        }
    }

    fn start_audio_plan(
        &mut self,
        ffmpeg: PathBuf,
        composition: &Composition,
        signature: (String, u64, u64, Option<String>),
        solo_track_id: Option<&str>,
        playhead_us: i64,
        cache: Arc<Mutex<AudioSegmentCache>>,
    ) {
        let window = AudioWindow::around(playhead_us);
        let clips = composition.audio_clips.clone();
        let videos = composition.video_clips.clone();
        let assets = composition.assets.clone();
        let tracks = composition.tracks.clone();
        let treatments = composition.text_audio.audio.clone();
        let buses = composition.text_audio.buses;
        let source_muted = composition.source_audio_muted_clip_ids.clone();
        let disabled = composition.disabled_clip_ids.clone();
        let playback_rates = composition.video_playback_rates.clone();
        let composition_audio_starts = composition
            .audio_clips
            .iter()
            .map(|clip| {
                (
                    clip.clip_id.clone(),
                    composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us),
                )
            })
            .collect::<HashMap<_, _>>();
        let solo = solo_track_id.map(str::to_owned);
        let worker_signature = signature.clone();
        let cancel = Arc::new(AudioPlanCancellation::default());
        let worker_cancel = cancel.clone();
        let (tx, rx) = mpsc::channel();
        self.audio_plan_signature = Some(signature.clone());
        self.audio_plan_attempted_window = Some(window);
        self.audio_plan_rx = Some(rx);
        self.audio_plan_loading = true;
        self.audio_plan_cancel = Some(cancel);
        thread::Builder::new()
            .name("studio-audio-plan-decode".into())
            .spawn(move || {
                let result = build_audio_plan(
                    &ffmpeg,
                    &clips,
                    &videos,
                    &assets,
                    &tracks,
                    &treatments,
                    buses,
                    &source_muted,
                    &disabled,
                    &playback_rates,
                    &composition_audio_starts,
                    solo.as_deref(),
                    window,
                    &cache,
                    &worker_cancel,
                );
                let _ = tx.send(AudioPlanResult {
                    signature: worker_signature,
                    window,
                    result,
                });
            })
            .map_err(|error| {
                self.audio_plan_loading = false;
                self.audio_plan_cancel = None;
                self.error = Some(format!("Impossible de préparer le mixage audio : {error}"));
                error.to_string()
            })
            .ok();
    }

    fn start_review_audio_plan(
        &mut self,
        ffmpeg: PathBuf,
        path: PathBuf,
        duration_us: i64,
        playhead_us: i64,
        signature: (String, u64, u64, Option<String>),
        cache: Arc<Mutex<AudioSegmentCache>>,
    ) {
        let window = AudioWindow::around(playhead_us);
        let worker_signature = signature.clone();
        let cache_key = signature.0.clone();
        let cancel = Arc::new(AudioPlanCancellation::default());
        let worker_cancel = cancel.clone();
        let (tx, rx) = mpsc::channel();
        self.audio_plan_signature = Some(signature);
        self.audio_plan_attempted_window = Some(window);
        self.audio_plan_rx = Some(rx);
        self.audio_plan_loading = true;
        self.audio_plan_cancel = Some(cancel);
        thread::Builder::new()
            .name("studio-review-audio-decode".into())
            .spawn(move || {
                let result = decode_review_audio_plan(
                    &ffmpeg,
                    &path,
                    duration_us,
                    window,
                    &cache,
                    &cache_key,
                    &worker_cancel,
                );
                let _ = tx.send(AudioPlanResult {
                    signature: worker_signature,
                    window,
                    result,
                });
            })
            .map_err(|error| {
                self.audio_plan_loading = false;
                self.audio_plan_cancel = None;
                self.error = Some(format!("Impossible de préparer l’audio du rendu : {error}"));
                error.to_string()
            })
            .ok();
    }

    fn poll_audio_plan(&mut self) {
        let Some(rx) = &self.audio_plan_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(result) => {
                self.audio_plan_rx = None;
                self.audio_plan_loading = false;
                self.audio_plan_cancel = None;
                if self.audio_plan_target_signature.as_ref() != Some(&result.signature) {
                    if self.audio_plan_signature.as_ref() == Some(&result.signature) {
                        self.audio_plan_signature = None;
                    }
                    return;
                }
                match result.result {
                    Ok(plan) => {
                        self.audio_plan_window = Some(result.window);
                        if let Some(audio) = &self.audio_output {
                            audio.set_plan(Arc::new(plan));
                        }
                        if self
                            .error
                            .as_deref()
                            .is_some_and(|error| error.contains("audio"))
                        {
                            self.error = None;
                        }
                    }
                    Err(error) => self.error = Some(error),
                }
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.audio_plan_rx = None;
                self.audio_plan_loading = false;
                if let Some(cancel) = self.audio_plan_cancel.take() {
                    cancel.cancel();
                }
                self.error = Some("Le worker du mixage audio s’est arrêté.".to_owned());
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    fn prepare_images(
        &mut self,
        ctx: &egui::Context,
        composition: &Composition,
        playhead_us: i64,
        playing: bool,
        solo_track_id: Option<&str>,
    ) {
        for clip in &composition.image_clips {
            let active = playhead_us >= clip.start_us
                && playhead_us < clip.start_us.saturating_add(clip.duration_us);
            let upcoming = playing
                && clip.start_us > playhead_us
                && clip.start_us.saturating_sub(playhead_us) <= PREFETCH_LEAD_US;
            if (active || upcoming) && !self.image_textures.contains_key(&clip.asset_id) {
                let Some(asset) = composition.asset(&clip.asset_id) else {
                    continue;
                };
                let resolved_path =
                    crate::project_media_paths::resolve_existing_media_path(&asset.path);
                self.request_image_load(ctx, &asset.asset_id, &asset.sha256, &resolved_path);
            }
        }
        for instance in &composition.image_sequencers {
            if !clip_renders(
                composition,
                &instance.instance_id,
                &instance.track_id,
                solo_track_id,
            ) {
                continue;
            }
            let active = playhead_us >= instance.start_us
                && playhead_us < instance.start_us.saturating_add(instance.duration_us);
            let upcoming = playing
                && instance.start_us > playhead_us
                && instance.start_us.saturating_sub(playhead_us) <= PREFETCH_LEAD_US;
            if !active && !upcoming {
                continue;
            }
            let reference_time_us = if active {
                playhead_us
            } else {
                instance.start_us
            };
            let Some(active_index) = sequencer_active_slot_index(instance, reference_time_us)
            else {
                continue;
            };
            for (slot_index, _) in sequencer_cells_for_layout(
                instance.layout,
                active_index,
                composition.width,
                composition.height,
            ) {
                let Some(asset_id) = slot_index
                    .and_then(|index| instance.slots.get(index))
                    .and_then(|slot| slot.asset_id.as_deref())
                else {
                    continue;
                };
                if self.image_textures.contains_key(asset_id) {
                    continue;
                }
                let Some(asset) = composition.asset(asset_id) else {
                    continue;
                };
                let resolved_path =
                    crate::project_media_paths::resolve_existing_media_path(&asset.path);
                self.request_image_load(ctx, &asset.asset_id, &asset.sha256, &resolved_path);
            }
        }
        for clip in &composition.quiz_clips {
            let Some(asset_id) = clip.clue_asset_id.as_deref() else {
                continue;
            };
            if !clip_renders(composition, &clip.clip_id, &clip.track_id, solo_track_id) {
                continue;
            }
            let active = playhead_us >= clip.start_us
                && playhead_us < clip.start_us.saturating_add(clip.duration_us);
            let upcoming = playing
                && clip.start_us > playhead_us
                && clip.start_us.saturating_sub(playhead_us) <= PREFETCH_LEAD_US;
            if (active || upcoming) && !self.image_textures.contains_key(asset_id) {
                let Some(asset) = composition.asset(asset_id) else {
                    continue;
                };
                let resolved_path =
                    crate::project_media_paths::resolve_existing_media_path(&asset.path);
                self.request_image_load(ctx, &asset.asset_id, &asset.sha256, &resolved_path);
            }
        }
    }

    fn request_image_load(
        &mut self,
        ctx: &egui::Context,
        asset_id: &str,
        sha256: &str,
        path: &Path,
    ) {
        if self.image_textures.contains_key(asset_id) || self.image_loads.contains_key(asset_id) {
            return;
        }
        let asset_id = asset_id.to_owned();
        let path = path.to_path_buf();
        let asset_sha256 = sha256.to_owned();
        let repaint = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.image_loads.insert(asset_id.clone(), rx);
        thread::Builder::new()
            .name(format!("studio-image-decode-{asset_id}"))
            .spawn(move || {
                let result = image::open(path)
                    .map(|image| {
                        let rgba = image.to_rgba8();
                        let (width, height) = rgba.dimensions();
                        (width, height, rgba.into_raw())
                    })
                    .map_err(|error| format!("Impossible de décoder l’image du montage : {error}"));
                let _ = tx.send(ImageLoadResult {
                    asset_id,
                    sha256: asset_sha256,
                    result,
                });
                repaint.request_repaint();
            })
            .ok();
    }

    fn poll_image_loads(&mut self, ctx: &egui::Context, composition: &Composition) {
        let ready = self
            .image_loads
            .iter()
            .filter_map(|(asset_id, rx)| match rx.try_recv() {
                Ok(result) => Some((asset_id.clone(), Ok(result))),
                Err(mpsc::TryRecvError::Disconnected) => Some((asset_id.clone(), Err(()))),
                Err(mpsc::TryRecvError::Empty) => None,
            })
            .collect::<Vec<_>>();
        for (asset_id, result) in ready {
            self.image_loads.remove(&asset_id);
            match result {
                Ok(ImageLoadResult {
                    asset_id: loaded_asset_id,
                    sha256,
                    result,
                }) => {
                    let is_current_asset = loaded_asset_id == asset_id
                        && composition
                            .asset(&asset_id)
                            .is_some_and(|asset| asset.sha256 == sha256);
                    if !is_current_asset {
                        continue;
                    }
                    match result {
                        Ok((width, height, rgba)) if width > 0 && height > 0 => {
                            let image = egui::ColorImage::from_rgba_unmultiplied(
                                [width as usize, height as usize],
                                &rgba,
                            );
                            let texture = ctx.load_texture(
                                format!("studio-image-{asset_id}"),
                                image,
                                egui::TextureOptions::LINEAR,
                            );
                            self.image_dimensions
                                .insert(asset_id.clone(), (width, height));
                            self.image_textures.insert(asset_id, texture);
                            ctx.request_repaint();
                        }
                        Err(error) => self.error = Some(error),
                        _ => {
                            self.error =
                                Some("Le chargement d’une image du montage a échoué.".to_owned())
                        }
                    }
                }
                Err(()) => {
                    self.error = Some("Le chargement d’une image du montage a échoué.".to_owned())
                }
            }
        }
    }

    fn prepare_video_decoders(
        &mut self,
        composition: &Composition,
        playhead_us: i64,
        playing: bool,
        seek_generation: u64,
        solo_track_id: Option<&str>,
        only_clip_ids: Option<&HashSet<String>>,
    ) {
        let Some(ffmpeg) = self.ffmpeg.clone() else {
            self.error = Some("FFmpeg n’est pas disponible pour le lecteur natif.".to_owned());
            return;
        };
        let mut retained = HashSet::new();
        let mut candidates = composition
            .video_clips
            .iter()
            .filter_map(|clip| {
                if only_clip_ids.is_some_and(|ids| !ids.contains(&clip.clip_id)) {
                    return None;
                }
                if !clip_renders(composition, &clip.clip_id, &clip.track_id, solo_track_id) {
                    return None;
                }
                let clip_end_us = clip.start_us.saturating_add(clip.duration_us);
                let active = playhead_us >= clip.start_us && playhead_us < clip_end_us;
                let within_prefetch = playing
                    && !active
                    && clip.start_us > playhead_us
                    && clip.start_us.saturating_sub(playhead_us) <= PREFETCH_LEAD_US;
                if !active && !within_prefetch {
                    return None;
                }
                Some((clip, active))
            })
            .collect::<Vec<_>>();
        candidates.sort_by_key(|(clip, active)| {
            (
                !active,
                Reverse(composition.track_index(&clip.track_id).unwrap_or_default()),
                clip.start_us,
            )
        });
        if candidates.len() > MAX_PREVIEW_VIDEO_DECODERS {
            candidates.truncate(MAX_PREVIEW_VIDEO_DECODERS);
            self.error = Some(format!(
                "L’aperçu est limité à {MAX_PREVIEW_VIDEO_DECODERS} décodeurs vidéo simultanés."
            ));
        } else if self
            .error
            .as_deref()
            .is_some_and(|error| error.starts_with("L’aperçu est limité à"))
        {
            self.error = None;
        }
        for (clip, active) in candidates {
            let clip_end_us = clip.start_us.saturating_add(clip.duration_us);
            let Some(asset) = composition.asset(&clip.asset_id) else {
                continue;
            };
            retained.insert(clip.clip_id.clone());
            let existing = self.video_decoders.get(&clip.clip_id);
            let existing_matches = existing.is_some_and(|slot| {
                slot.asset_sha256 == asset.sha256
                    && if active {
                        if playing {
                            !slot.single_frame && slot.seek_generation == seek_generation
                        } else {
                            slot.single_frame && slot.seek_generation == seek_generation
                        }
                    } else {
                        slot.single_frame
                    }
            });
            if existing_matches {
                continue;
            }

            let single_frame = !active || !playing;
            let source_at_us = if active {
                clip.source_in_us.saturating_add(
                    ((playhead_us.saturating_sub(clip.start_us).max(0) as f64)
                        * composition.video_playback_rate(&clip.clip_id))
                        as i64,
                )
            } else {
                clip.source_in_us
            };
            let start_timeline_us = if active {
                playhead_us.max(0)
            } else {
                clip.start_us
            };
            let frame_duration_us = (u64::from(composition.fps_den.max(1)) * 1_000_000
                / u64::from(composition.fps_num.max(1)))
            .max(1) as i64;
            let is_resuming_prefetch = active
                && playing
                && existing.is_some_and(|slot| slot.single_frame && slot.decoder.realtime);
            let (source_at_us, start_timeline_us) = if is_resuming_prefetch {
                (
                    source_at_us.saturating_add(
                        (frame_duration_us as f64 * composition.video_playback_rate(&clip.clip_id))
                            as i64,
                    ),
                    start_timeline_us.saturating_add(frame_duration_us),
                )
            } else {
                (source_at_us, start_timeline_us)
            };
            let remaining_us = if active {
                clip_end_us
                    .saturating_sub(playhead_us)
                    .max(frame_duration_us)
            } else {
                clip.duration_us
            };
            let (width, height) = preview_dimensions(asset.width, asset.height);
            let resolved_path =
                crate::project_media_paths::resolve_existing_media_path(&asset.path);
            let request = VideoDecodeRequest {
                ffmpeg: ffmpeg.clone(),
                asset_path: resolved_path,
                source_in_us: source_at_us,
                start_timeline_us,
                duration_us: remaining_us,
                playback_rate: composition.video_playback_rate(&clip.clip_id),
                fps_num: composition.fps_num,
                fps_den: composition.fps_den,
                width,
                height,
                realtime: playing,
                single_frame,
                subtle_look: composition
                    .clip_visual_variations(&clip.clip_id)
                    .subtle_look,
            };
            match AsyncClipDecoder::spawn(clip.clip_id.clone(), request) {
                Ok(decoder) => {
                    self.video_decoders.insert(
                        clip.clip_id.clone(),
                        DecoderSlot {
                            decoder,
                            asset_sha256: asset.sha256.clone(),
                            single_frame,
                            seek_generation,
                        },
                    );
                    self.last_frame_ready = false;
                }
                Err(error) => self.error = Some(error),
            }
        }
        self.video_decoders.retain(|clip_id, _| {
            retained.contains(clip_id)
                || (self.active_cached_composition && clip_id == "motion-cache")
        });
        self.video_textures
            .retain(|clip_id, _| self.video_decoders.contains_key(clip_id));
    }

    fn poll_video_frames(&mut self, ctx: &egui::Context, playhead_us: i64) {
        let failures = self
            .video_decoders
            .iter()
            .filter_map(|(clip_id, slot)| {
                slot.decoder
                    .take_error()
                    .map(|error| (clip_id.clone(), error))
            })
            .collect::<Vec<_>>();
        for (clip_id, error) in failures {
            self.error = Some(format!("Décodage vidéo de {clip_id} impossible : {error}"));
            self.last_frame_ready = true;
        }
        let ready = self
            .video_decoders
            .iter()
            .filter_map(|(clip_id, slot)| {
                slot.decoder
                    .ring
                    .pop_latest_at_or_before(playhead_us)
                    .map(|frame| (clip_id.clone(), frame))
            })
            .collect::<Vec<_>>();
        for (clip_id, frame) in ready {
            if let Some((width, height, rgba)) =
                quiz_painter::blur_video_frame_rgba(frame.width, frame.height, &frame.rgba_data)
            {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [width as usize, height as usize],
                    &rgba,
                );
                if let Some(texture) = self.video_blur_textures.get_mut(&clip_id) {
                    texture.set(image, egui::TextureOptions::LINEAR);
                } else {
                    self.video_blur_textures.insert(
                        clip_id.clone(),
                        ctx.load_texture(
                            format!("studio-video-blur-{clip_id}"),
                            image,
                            egui::TextureOptions::LINEAR,
                        ),
                    );
                }
            }
            let dimensions = [frame.width as usize, frame.height as usize];
            let color_image =
                egui::ColorImage::from_rgba_unmultiplied(dimensions, &frame.rgba_data);
            if let Some(texture) = self.video_textures.get_mut(&clip_id) {
                texture.set(color_image, egui::TextureOptions::LINEAR);
            } else {
                self.video_textures.insert(
                    clip_id.clone(),
                    ctx.load_texture(
                        format!("studio-video-{clip_id}"),
                        color_image,
                        egui::TextureOptions::LINEAR,
                    ),
                );
            }
            if let Some(slot) = self.video_decoders.get(&clip_id) {
                slot.decoder.ring.recycle_frame(frame);
            }
            self.last_frame_ready = true;
            if self
                .error
                .as_deref()
                .is_some_and(|error| error.starts_with(&format!("Décodage vidéo de {clip_id}")))
            {
                self.error = None;
            }
            ctx.request_repaint();
        }
    }

    fn compose_preview_layers(
        &mut self,
        composition: &Composition,
        time_us: i64,
        solo_track_id: Option<&str>,
    ) {
        let mut layers = Vec::new();
        for clip in composition.video_clips.iter().filter(|clip| {
            clip.start_us <= time_us
                && time_us < clip.start_us.saturating_add(clip.duration_us)
                && clip_renders(composition, &clip.clip_id, &clip.track_id, solo_track_id)
        }) {
            if let Some(texture) = self.video_textures.get(&clip.clip_id) {
                layers.push(PreviewLayer {
                    texture: Some(texture.clone()),
                    fit_mode: composition.video_fit_mode(&clip.clip_id),
                    canvas_background: canvas_background_color(composition, &clip.clip_id),
                    track_index: composition.track_index(&clip.track_id).unwrap_or_default(),
                    animation: Some(video_preview_animation(
                        composition,
                        &clip.clip_id,
                        clip.start_us,
                        clip.duration_us,
                        time_us,
                    )),
                    flip_horizontal: composition
                        .clip_visual_variations(&clip.clip_id)
                        .flip_horizontal,
                    sequencer: None,
                    ready: true,
                });
            }
        }
        for clip in composition.image_clips.iter().filter(|clip| {
            clip.start_us <= time_us
                && time_us < clip.start_us.saturating_add(clip.duration_us)
                && clip_renders(composition, &clip.clip_id, &clip.track_id, solo_track_id)
        }) {
            if let Some(texture) = self.image_textures.get(&clip.asset_id) {
                layers.push(PreviewLayer {
                    texture: Some(texture.clone()),
                    fit_mode: composition.media_fit_mode(&clip.clip_id),
                    canvas_background: canvas_background_color(composition, &clip.clip_id),
                    track_index: composition.track_index(&clip.track_id).unwrap_or_default(),
                    animation: Some(preview_animation(
                        composition,
                        &clip.clip_id,
                        clip.start_us,
                        time_us,
                    )),
                    flip_horizontal: false,
                    sequencer: None,
                    ready: true,
                });
            }
        }
        for instance in composition.image_sequencers.iter().filter(|instance| {
            time_us >= instance.start_us
                && time_us < instance.start_us.saturating_add(instance.duration_us)
                && clip_renders(
                    composition,
                    &instance.instance_id,
                    &instance.track_id,
                    solo_track_id,
                )
        }) {
            let Some(active_index) = sequencer_active_slot_index(instance, time_us) else {
                continue;
            };
            let accent = parse_color(&instance.accent_color).map_or(
                egui::Color32::from_rgb(239, 71, 111),
                |[red, green, blue]| egui::Color32::from_rgb(red, green, blue),
            );
            let cells = sequencer_cells_for_layout(
                instance.layout,
                active_index,
                composition.width,
                composition.height,
            )
            .into_iter()
            .map(|(slot_index, relative_rect)| {
                let slot = slot_index.and_then(|index| instance.slots.get(index));
                let asset_id = slot.and_then(|slot| slot.asset_id.as_deref());
                let texture = asset_id
                    .and_then(|asset_id| self.image_textures.get(asset_id))
                    .cloned();
                SequencerPreviewCell {
                    texture,
                    requires_texture: asset_id.is_some(),
                    relative_rect,
                    fit_mode: match slot.map(|slot| slot.crop_mode).unwrap_or_default() {
                        SequencerCropMode::Cover => MediaFitMode::Cover,
                        SequencerCropMode::Contain => MediaFitMode::Contain,
                    },
                    label: slot.map_or_else(String::new, |slot| slot.custom_label.clone()),
                }
            })
            .collect::<Vec<_>>();
            let required_assets_ready = cells
                .iter()
                .all(|cell| !cell.requires_texture || cell.texture.is_some());
            let active_slot = &instance.slots[active_index];
            let total = instance.slots.len();
            layers.push(PreviewLayer {
                texture: cells.iter().find_map(|cell| cell.texture.clone()),
                fit_mode: MediaFitMode::Cover,
                canvas_background: None,
                track_index: composition
                    .track_index(&instance.track_id)
                    .unwrap_or_default(),
                animation: None,
                flip_horizontal: false,
                sequencer: Some(SequencerPreview {
                    layout: instance.layout,
                    cells,
                    accent,
                    annotation: active_slot.custom_label.clone(),
                    position: active_index + 1,
                    total,
                    progress: (time_us.saturating_sub(instance.start_us) as f32
                        / instance.duration_us.max(1) as f32)
                        .clamp(0.0, 1.0),
                }),
                ready: required_assets_ready,
            });
        }
        self.preview_layers = layers;
    }
}

fn sequencer_active_slot_index(instance: &ImageSequencerInstance, time_us: i64) -> Option<usize> {
    if time_us < instance.start_us
        || time_us >= instance.start_us.saturating_add(instance.duration_us)
    {
        return None;
    }
    let local_time_us = time_us.saturating_sub(instance.start_us);
    let mut cursor_us = 0_i64;
    for (index, slot) in instance.slots.iter().enumerate() {
        let end_us = cursor_us.saturating_add(slot.duration_us);
        if local_time_us < end_us {
            return Some(index);
        }
        cursor_us = end_us;
    }
    None
}

fn sequencer_cells_for_layout(
    layout: SequencerLayout,
    active_index: usize,
    width: u32,
    height: u32,
) -> Vec<(Option<usize>, egui::Rect)> {
    let canvas_width = width.max(1) as f32;
    let canvas_height = height.max(1) as f32;
    let rect = |x: f32, y: f32, cell_width: f32, cell_height: f32| {
        egui::Rect::from_min_max(
            egui::pos2(x / canvas_width, y / canvas_height),
            egui::pos2(
                (x + cell_width).min(canvas_width) / canvas_width,
                (y + cell_height).min(canvas_height) / canvas_height,
            ),
        )
    };
    let slot_index = |offset: isize| {
        let index = active_index as isize + offset;
        (index >= 0).then_some(index as usize)
    };
    match layout {
        SequencerLayout::FullBleed | SequencerLayout::TimelineAxis => {
            vec![(
                Some(active_index),
                rect(0.0, 0.0, canvas_width, canvas_height),
            )]
        }
        SequencerLayout::AnnotatedCard => vec![(
            Some(active_index),
            rect(
                canvas_width * 0.06,
                canvas_height * 0.06,
                canvas_width * 0.88,
                canvas_height * 0.88,
            ),
        )],
        SequencerLayout::DetailPair | SequencerLayout::CollageThree => {
            let detail = layout == SequencerLayout::DetailPair;
            let padding = canvas_width.min(canvas_height) * if detail { 0.012 } else { 0.01 };
            let gap = padding;
            let inner_width = (canvas_width - 2.0 * padding).max(1.0);
            let inner_height = (canvas_height - 2.0 * padding).max(1.0);
            let ratio = if detail { 1.75 } else { 1.55 };
            let column_width = ((inner_width - gap).max(1.0) / (ratio + 1.0)) * ratio;
            let right_width = (inner_width - gap - column_width).max(1.0);
            let row_height = ((inner_height - gap).max(1.0) / 2.0).max(1.0);
            let lead = rect(padding, padding, column_width, inner_height);
            let upper = rect(
                padding + column_width + gap,
                padding,
                right_width,
                row_height,
            );
            let lower = rect(
                padding + column_width + gap,
                padding + row_height + gap,
                right_width,
                row_height,
            );
            if detail {
                vec![
                    (Some(active_index), lead),
                    (slot_index(-1), upper),
                    (slot_index(1), lower),
                ]
            } else {
                vec![
                    (Some(active_index), lead),
                    (slot_index(1), upper),
                    (slot_index(2), lower),
                ]
            }
        }
        SequencerLayout::SplitCompare => {
            let padding = canvas_width.min(canvas_height) * 0.01;
            let gap = padding;
            let inner_width = (canvas_width - 2.0 * padding).max(1.0);
            let inner_height = (canvas_height - 2.0 * padding).max(1.0);
            let column_width = ((inner_width - gap).max(1.0) / 2.0).max(1.0);
            vec![
                (
                    Some(active_index),
                    rect(padding, padding, column_width, inner_height),
                ),
                (
                    slot_index(1),
                    rect(
                        padding + column_width + gap,
                        padding,
                        column_width,
                        inner_height,
                    ),
                ),
            ]
        }
        SequencerLayout::Filmstrip => {
            let padding = canvas_width.min(canvas_height) * 0.01;
            let gap = padding;
            let inner_width = (canvas_width - 2.0 * padding).max(1.0);
            let inner_height = (canvas_height - 2.0 * padding).max(1.0);
            let strip_height = canvas_height * 0.23;
            let hero_height = (inner_height - gap - strip_height).max(1.0);
            let thumbnail_width = ((inner_width - 2.0 * gap).max(1.0) / 3.0).max(1.0);
            let strip_y = padding + hero_height + gap;
            vec![
                (
                    Some(active_index),
                    rect(padding, padding, inner_width, hero_height),
                ),
                (
                    slot_index(-1),
                    rect(padding, strip_y, thumbnail_width, strip_height),
                ),
                (
                    Some(active_index),
                    rect(
                        padding + thumbnail_width + gap,
                        strip_y,
                        thumbnail_width,
                        strip_height,
                    ),
                ),
                (
                    slot_index(1),
                    rect(
                        padding + 2.0 * (thumbnail_width + gap),
                        strip_y,
                        thumbnail_width,
                        strip_height,
                    ),
                ),
            ]
        }
        SequencerLayout::ProofStats | SequencerLayout::RevealCta => Vec::new(),
    }
}

impl Drop for NativePlaybackEngine {
    fn drop(&mut self) {
        self.cancel_audio_plan_worker();
        self.cancel_motion_cache();
    }
}

fn review_audio_plan_signature(
    version_id: &str,
    version_sha256: &str,
) -> (String, u64, u64, Option<String>) {
    (format!("review:{version_id}:{version_sha256}"), 0, 0, None)
}

#[allow(clippy::too_many_arguments)]
fn build_audio_plan(
    ffmpeg: &Path,
    audio_clips: &[crate::editing_studio::AudioClip],
    video_clips: &[crate::editing_studio::VideoClip],
    assets: &[CompositionAsset],
    tracks: &[crate::editing_studio::CompositionTrack],
    treatments: &[crate::editing_studio::AudioTreatment],
    buses: crate::editing_studio::AudioBusGains,
    source_muted_clip_ids: &std::collections::BTreeSet<String>,
    disabled_clip_ids: &std::collections::BTreeSet<String>,
    playback_rates: &std::collections::BTreeMap<String, f64>,
    audio_starts: &HashMap<String, i64>,
    solo_track_id: Option<&str>,
    window: AudioWindow,
    cache: &Mutex<AudioSegmentCache>,
    cancel: &AudioPlanCancellation,
) -> Result<AudioMixPlan, String> {
    let mut result = Vec::new();
    let mut memory_budget = AudioPlanMemoryBudget::default();
    let any_treatment_solo = treatments.iter().any(|treatment| treatment.solo);
    for clip in audio_clips {
        if cancel.is_cancelled() {
            return Err("Décodage audio annulé.".to_owned());
        }
        if disabled_clip_ids.contains(&clip.clip_id) {
            continue;
        }
        let Some(asset) = assets.iter().find(|asset| asset.asset_id == clip.asset_id) else {
            continue;
        };
        let treatment = treatments
            .iter()
            .find(|treatment| treatment.clip_id == clip.clip_id);
        let track_muted = tracks
            .iter()
            .find(|track| track.track_id == clip.track_id)
            .is_some_and(|track| track.muted);
        let muted = track_muted
            || treatment.is_some_and(|treatment| treatment.muted)
            || (any_treatment_solo && !treatment.is_some_and(|treatment| treatment.solo))
            || solo_track_id.is_some_and(|track_id| track_id != clip.track_id);
        let source_rate = 1.0;
        let clip_start_us = audio_starts
            .get(&clip.clip_id)
            .copied()
            .unwrap_or(clip.start_us);
        let clip_end_us = clip_start_us.saturating_add(clip.duration_us.max(0));
        let sample_start_us = clip_start_us.max(window.start_us);
        let sample_end_us = clip_end_us.min(window.end_us);
        let samples = if muted || sample_end_us <= sample_start_us {
            Vec::new()
        } else {
            let source_start_us = clip.source_in_us.saturating_add(
                ((sample_start_us.saturating_sub(clip_start_us)) as f64 * source_rate)
                    .round()
                    .clamp(0.0, i64::MAX as f64) as i64,
            );
            let samples = source_samples(
                cache,
                ffmpeg,
                asset,
                source_start_us,
                sample_end_us.saturating_sub(sample_start_us),
                source_rate,
                false,
                cancel,
            )?;
            memory_budget.account(&samples)?;
            samples
        };
        let ducking = treatment.and_then(|treatment| {
            treatment.ducking.as_ref().map(|ducking| AudioDuckingMix {
                voice_clip_ids: ducking.voice_clip_ids.clone(),
                target_gain: ducking.target_gain,
                attack_us: ducking.attack_us,
                release_us: ducking.release_us,
            })
        });
        result.push(AudioClipMix {
            clip_id: clip.clip_id.clone(),
            kind: clip.kind,
            start_us: clip_start_us,
            source_in_us: clip.source_in_us,
            duration_us: clip.duration_us,
            source_rate,
            gain: clip.gain,
            fade_in_us: clip.fade_in_us,
            fade_out_us: clip.fade_out_us,
            muted,
            samples,
            envelope: treatment.map_or_else(Vec::new, |treatment| treatment.envelope.clone()),
            ducking,
        });
    }
    for clip in video_clips {
        if cancel.is_cancelled() {
            return Err("Décodage audio annulé.".to_owned());
        }
        if source_muted_clip_ids.contains(&clip.clip_id)
            || disabled_clip_ids.contains(&clip.clip_id)
            || solo_track_id.is_some_and(|track_id| track_id != clip.track_id)
            || tracks
                .iter()
                .find(|track| track.track_id == clip.track_id)
                .is_some_and(|track| track.muted)
        {
            continue;
        }
        let Some(asset) = assets.iter().find(|asset| asset.asset_id == clip.asset_id) else {
            continue;
        };
        let source_rate = playback_rates
            .get(&clip.clip_id)
            .copied()
            .filter(|rate| rate.is_finite())
            .unwrap_or(1.0)
            .clamp(0.25, 4.0);
        let clip_end_us = clip.start_us.saturating_add(clip.duration_us.max(0));
        let sample_start_us = clip.start_us.max(window.start_us);
        let sample_end_us = clip_end_us.min(window.end_us);
        if sample_end_us <= sample_start_us {
            continue;
        }
        let source_start_us = clip.source_in_us.saturating_add(
            ((sample_start_us.saturating_sub(clip.start_us)) as f64 * source_rate)
                .round()
                .clamp(0.0, i64::MAX as f64) as i64,
        );
        let samples = match source_samples(
            cache,
            ffmpeg,
            asset,
            source_start_us,
            sample_end_us.saturating_sub(sample_start_us),
            source_rate,
            true,
            cancel,
        ) {
            Ok(samples) => samples,
            Err(error) if cancel.is_cancelled() => return Err(error),
            Err(_) => continue,
        };
        memory_budget.account(&samples)?;
        result.push(AudioClipMix {
            clip_id: clip.clip_id.clone(),
            kind: AudioClipKind::Effect,
            start_us: clip.start_us,
            source_in_us: clip.source_in_us,
            duration_us: clip.duration_us,
            source_rate,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            muted: false,
            samples,
            envelope: Vec::new(),
            ducking: None,
        });
    }
    let used_segments = result
        .iter()
        .flat_map(|clip| clip.samples.iter())
        .map(|segment| (segment.asset_sha256.clone(), segment.chunk_index))
        .collect::<HashSet<_>>();
    cache
        .lock()
        .map_err(|_| "Le cache audio est indisponible.".to_owned())?
        .retain_only(&used_segments);
    Ok(AudioMixPlan {
        clips: result,
        window,
        buses,
    })
}

#[allow(clippy::too_many_arguments)]
fn source_samples(
    cache: &Mutex<AudioSegmentCache>,
    ffmpeg: &Path,
    asset: &CompositionAsset,
    source_in_us: i64,
    duration_us: i64,
    playback_rate: f64,
    optional_audio: bool,
    cancel: &AudioPlanCancellation,
) -> Result<Vec<AudioSampleSegment>, String> {
    let playback_rate = if playback_rate.is_finite() {
        playback_rate.clamp(0.25, 4.0)
    } else {
        1.0
    };
    let decoded_duration_us = (duration_us.max(1) as f64 * playback_rate)
        .ceil()
        .min(i64::MAX as f64) as i64;
    source_sample_segments(
        cache,
        ffmpeg,
        Path::new(&asset.path),
        &asset.sha256,
        &asset.name,
        source_in_us,
        decoded_duration_us,
        optional_audio,
        cancel,
    )
}

#[allow(clippy::too_many_arguments)]
fn source_sample_segments(
    cache: &Mutex<AudioSegmentCache>,
    ffmpeg: &Path,
    path: &Path,
    sha256: &str,
    name: &str,
    source_in_us: i64,
    duration_us: i64,
    optional_audio: bool,
    cancel: &AudioPlanCancellation,
) -> Result<Vec<AudioSampleSegment>, String> {
    let start_us = source_in_us.max(0);
    let end_us = start_us.saturating_add(duration_us.max(1));
    if end_us <= start_us {
        return Ok(Vec::new());
    }
    let first_chunk = (start_us / AUDIO_SEGMENT_DURATION_US) as u64;
    let last_chunk = (end_us.saturating_sub(1) / AUDIO_SEGMENT_DURATION_US) as u64;
    let mut segments = Vec::with_capacity((last_chunk - first_chunk + 1).min(8) as usize);
    for chunk_index in first_chunk..=last_chunk {
        if cancel.is_cancelled() {
            return Err("Décodage audio annulé.".to_owned());
        }
        let chunk_start_us = (chunk_index as i64).saturating_mul(AUDIO_SEGMENT_DURATION_US);
        let samples = {
            let mut cache = cache
                .lock()
                .map_err(|_| "Le cache audio est indisponible.".to_owned())?;
            cache.get(sha256, chunk_index)
        };
        let samples = if let Some(samples) = samples {
            samples
        } else {
            let decoded = decode_audio_samples(
                ffmpeg,
                path,
                chunk_start_us,
                AUDIO_SEGMENT_DURATION_US,
                MAX_AUDIO_SEGMENT_BYTES,
                optional_audio,
                cancel,
            )
            .map_err(|error| format!("Décodage audio impossible pour « {name} » : {error}"))?;
            let decoded: Arc<[f32]> = decoded.into();
            cache
                .lock()
                .map_err(|_| "Le cache audio est indisponible.".to_owned())?
                .insert(sha256, chunk_index, decoded)
        };
        if !samples.is_empty() {
            segments.push(AudioSampleSegment {
                asset_sha256: sha256.to_owned(),
                chunk_index,
                source_start_us: chunk_start_us,
                samples,
            });
        }
    }
    Ok(segments)
}

fn estimated_pcm_bytes(duration_us: i64) -> usize {
    (duration_us.max(0) as u128)
        .saturating_mul(48_000)
        .saturating_mul(2)
        .saturating_mul(std::mem::size_of::<f32>() as u128)
        .div_ceil(1_000_000)
        .min(usize::MAX as u128) as usize
}

fn decode_audio_samples(
    ffmpeg: &Path,
    path: &Path,
    source_in_us: i64,
    duration_us: i64,
    max_bytes: usize,
    optional_audio: bool,
    cancel: &AudioPlanCancellation,
) -> Result<Vec<f32>, String> {
    if cancel.is_cancelled() {
        return Err("Décodage audio annulé.".to_owned());
    }
    let expected_bytes = estimated_pcm_bytes(duration_us);
    if expected_bytes > max_bytes {
        return Err("Le segment audio dépasse la limite mémoire du lecteur.".to_owned());
    }
    let map = if optional_audio { "0:a:0?" } else { "0:a:0" };
    let mut child = crate::system_command::background_command(ffmpeg)
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-threads")
        .arg("1")
        .arg("-filter_threads")
        .arg("1")
        .arg("-ss")
        .arg(seconds_arg(source_in_us))
        .arg("-i")
        .arg(path)
        .arg("-map")
        .arg(map)
        .arg("-t")
        .arg(seconds_arg(duration_us))
        .arg("-vn")
        .arg("-sn")
        .arg("-dn")
        .arg("-ac")
        .arg("2")
        .arg("-ar")
        .arg("48000")
        .arg("-c:a")
        .arg("pcm_f32le")
        .arg("-f")
        .arg("f32le")
        .arg("pipe:1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("FFmpeg ne démarre pas : {error}"))?;
    let mut samples = Vec::with_capacity(expected_bytes / std::mem::size_of::<f32>());
    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err("FFmpeg n’a pas ouvert le flux audio.".to_owned());
    };
    cancel.attach_child(child)?;
    {
        let mut sample_bytes = [0_u8; std::mem::size_of::<f32>()];
        loop {
            if cancel.is_cancelled() {
                cancel.kill_and_wait();
                return Err("Décodage audio annulé.".to_owned());
            }
            match stdout.read_exact(&mut sample_bytes) {
                Ok(()) => {
                    if samples.len() >= max_bytes / std::mem::size_of::<f32>() {
                        cancel.kill_and_wait();
                        return Err(
                            "FFmpeg a dépassé la limite mémoire réservée au mix audio.".to_owned()
                        );
                    }
                    samples.push(f32::from_le_bytes(sample_bytes));
                }
                Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => break,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    cancel.kill_and_wait();
                    return Err(format!(
                        "Lecture des échantillons audio impossible : {error}"
                    ));
                }
            }
        }
    }
    let status = cancel
        .take_active_child()?
        .wait()
        .map_err(|error| format!("Attente de FFmpeg impossible : {error}"))?;
    if cancel.is_cancelled() {
        return Err("Décodage audio annulé.".to_owned());
    }
    if !status.success() {
        if optional_audio {
            return Ok(Vec::new());
        }
        return Err(format!("FFmpeg a terminé avec le code {status}."));
    }
    Ok(samples)
}

fn decode_review_audio_plan(
    ffmpeg: &Path,
    path: &Path,
    duration_us: i64,
    window: AudioWindow,
    cache: &Mutex<AudioSegmentCache>,
    cache_key: &str,
    cancel: &AudioPlanCancellation,
) -> Result<AudioMixPlan, String> {
    let source_end_us = window.end_us.min(duration_us.max(0));
    let samples = if source_end_us <= window.start_us {
        Vec::new()
    } else {
        source_sample_segments(
            cache,
            ffmpeg,
            path,
            cache_key,
            "rendu audio",
            window.start_us,
            source_end_us.saturating_sub(window.start_us),
            true,
            cancel,
        )?
    };
    let mut memory_budget = AudioPlanMemoryBudget::default();
    memory_budget.account(&samples)?;
    let used_segments = samples
        .iter()
        .map(|segment| (segment.asset_sha256.clone(), segment.chunk_index))
        .collect::<HashSet<_>>();
    cache
        .lock()
        .map_err(|_| "Le cache audio est indisponible.".to_owned())?
        .retain_only(&used_segments);
    let clip = AudioClipMix {
        clip_id: "review-audio".to_owned(),
        kind: AudioClipKind::Effect,
        start_us: 0,
        source_in_us: 0,
        duration_us: duration_us.max(0),
        source_rate: 1.0,
        gain: 1.0,
        fade_in_us: 0,
        fade_out_us: 0,
        muted: false,
        samples,
        envelope: Vec::new(),
        ducking: None,
    };
    Ok(AudioMixPlan {
        clips: vec![clip],
        window,
        // La revue joue un fichier déjà mixé : la console ne doit pas le rescanner.
        buses: crate::editing_studio::AudioBusGains::default(),
    })
}

fn track_visible(composition: &Composition, track_id: &str, solo_track_id: Option<&str>) -> bool {
    let visible = composition
        .tracks
        .iter()
        .find(|track| track.track_id == track_id)
        .is_none_or(|track| track.visible);
    visible && solo_track_id.is_none_or(|solo| solo == track_id)
}

/// A clip reaches the rendered output only when its track is visible and the user has not
/// switched it off (`V` / "Désactiver le clip").
fn clip_renders(
    composition: &Composition,
    clip_id: &str,
    track_id: &str,
    solo_track_id: Option<&str>,
) -> bool {
    !composition.clip_is_disabled(clip_id) && track_visible(composition, track_id, solo_track_id)
}

fn asset_metadata_fingerprint(composition: &Composition) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for asset in &composition.assets {
        asset.asset_id.hash(&mut hasher);
        asset.path.hash(&mut hasher);
        match std::fs::metadata(&asset.path) {
            Ok(metadata) => {
                metadata.len().hash(&mut hasher);
                metadata
                    .modified()
                    .ok()
                    .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
                    .map(|duration| (duration.as_secs(), duration.subsec_nanos()))
                    .hash(&mut hasher);
            }
            Err(_) => {
                "missing".hash(&mut hasher);
            }
        }
    }
    hasher.finish()
}

fn select_top_video(
    composition: &Composition,
    time_us: i64,
) -> Option<(&crate::editing_studio::VideoClip, &CompositionAsset)> {
    composition
        .video_clips
        .iter()
        .filter(|clip| {
            clip.start_us <= time_us
                && time_us < clip.start_us.saturating_add(clip.duration_us)
                && clip_renders(composition, &clip.clip_id, &clip.track_id, None)
        })
        .max_by_key(|clip| composition.track_index(&clip.track_id).unwrap_or_default())
        .and_then(|clip| composition.asset(&clip.asset_id).map(|asset| (clip, asset)))
}

fn select_top_image(
    composition: &Composition,
    time_us: i64,
) -> Option<&crate::editing_studio::ImageClip> {
    composition
        .image_clips
        .iter()
        .filter(|clip| {
            clip.start_us <= time_us
                && time_us < clip.start_us.saturating_add(clip.duration_us)
                && clip_renders(composition, &clip.clip_id, &clip.track_id, None)
        })
        .max_by_key(|clip| composition.track_index(&clip.track_id).unwrap_or_default())
}

fn preview_animation(
    composition: &Composition,
    clip_id: &str,
    clip_start_us: i64,
    time_us: i64,
) -> PreviewAnimation {
    let local_time_us = time_us.saturating_sub(clip_start_us).max(0);
    let value = |property| evaluate_property(composition, clip_id, property, local_time_us) as f32;
    PreviewAnimation {
        position_x: value(AnimationProperty::PositionX) / composition.width.max(1) as f32,
        position_y: value(AnimationProperty::PositionY) / composition.height.max(1) as f32,
        scale_x: value(AnimationProperty::ScaleX).clamp(0.0, 20.0),
        scale_y: value(AnimationProperty::ScaleY).clamp(0.0, 20.0),
        rotation_degrees: value(AnimationProperty::RotationDegrees),
        opacity: value(AnimationProperty::Opacity).clamp(0.0, 1.0),
    }
}

fn video_preview_animation(
    composition: &Composition,
    clip_id: &str,
    clip_start_us: i64,
    clip_duration_us: i64,
    time_us: i64,
) -> PreviewAnimation {
    let mut animation = preview_animation(composition, clip_id, clip_start_us, time_us);
    let variations = composition.clip_visual_variations(clip_id);
    let progress = if clip_duration_us > 0 {
        (time_us.saturating_sub(clip_start_us) as f32 / clip_duration_us as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let crop_scale = if variations.reframe_crop { 1.04 } else { 1.0 };
    let zoom_scale = if variations.slow_zoom {
        1.0 + 0.05 * progress
    } else {
        1.0
    };
    animation.scale_x *= crop_scale * zoom_scale;
    animation.scale_y *= crop_scale * zoom_scale;
    animation
}

fn canvas_background_color(composition: &Composition, clip_id: &str) -> Option<egui::Color32> {
    if composition.canvas_background_mode(clip_id) != CanvasBackgroundMode::SolidColor {
        return None;
    }
    parse_color(composition.canvas_background_color(clip_id))
        .map(|[red, green, blue]| egui::Color32::from_rgb(red, green, blue))
}

fn lower_video_for_quiz<'a>(
    composition: &'a Composition,
    quiz: &crate::editing_studio::QuizClip,
    time_us: i64,
    solo_track_id: Option<&str>,
) -> Option<&'a crate::editing_studio::VideoClip> {
    let quiz_track_index = composition.track_index(&quiz.track_id).unwrap_or_default();
    composition
        .video_clips
        .iter()
        .filter(|video| {
            video.start_us <= time_us
                && time_us < video.start_us.saturating_add(video.duration_us)
                && composition.track_index(&video.track_id).unwrap_or_default() < quiz_track_index
                && clip_renders(composition, &video.clip_id, &video.track_id, solo_track_id)
        })
        .max_by_key(|video| {
            (
                composition.track_index(&video.track_id).unwrap_or_default(),
                video.start_us,
            )
        })
}

fn paint_preview_layer(painter: &egui::Painter, rect: egui::Rect, layer: &PreviewLayer) {
    if let Some(sequencer) = layer.sequencer.as_ref() {
        paint_sequencer_preview(painter, rect, sequencer);
        return;
    }
    if let Some(color) = layer.canvas_background {
        painter.rect_filled(rect, 0.0, color);
    }
    if let Some(texture) = layer.texture.as_ref() {
        paint_texture_fit(
            painter,
            rect,
            texture,
            layer.fit_mode,
            layer.animation,
            layer.flip_horizontal,
        );
    }
}

fn paint_sequencer_preview(
    painter: &egui::Painter,
    rect: egui::Rect,
    sequencer: &SequencerPreview,
) {
    if !matches!(
        sequencer.layout,
        SequencerLayout::FullBleed | SequencerLayout::TimelineAxis
    ) {
        painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(7, 17, 27));
    }
    for cell in &sequencer.cells {
        let cell_rect = egui::Rect::from_min_max(
            egui::pos2(
                rect.left() + cell.relative_rect.left() * rect.width(),
                rect.top() + cell.relative_rect.top() * rect.height(),
            ),
            egui::pos2(
                rect.left() + cell.relative_rect.right() * rect.width(),
                rect.top() + cell.relative_rect.bottom() * rect.height(),
            ),
        );
        if !cell_rect.is_positive() {
            continue;
        }
        painter.rect_filled(cell_rect, 0.0, egui::Color32::from_rgb(11, 32, 48));
        if let Some(texture) = cell.texture.as_ref() {
            paint_texture_fit(painter, cell_rect, texture, cell.fit_mode, None, false);
        }
        if !cell.label.trim().is_empty() {
            let pad = (cell_rect.height() * 0.04).clamp(3.0, 12.0);
            let label_rect = egui::Rect::from_min_max(
                egui::pos2(cell_rect.left() + pad, cell_rect.bottom() - pad - 24.0),
                egui::pos2(cell_rect.right() - pad, cell_rect.bottom() - pad),
            );
            painter.rect_filled(
                label_rect,
                egui::CornerRadius::same(5),
                egui::Color32::from_rgba_unmultiplied(8, 17, 31, 220),
            );
            painter.text(
                label_rect.center(),
                egui::Align2::CENTER_CENTER,
                &cell.label,
                egui::FontId::proportional((cell_rect.height() * 0.045).clamp(10.0, 16.0)),
                egui::Color32::WHITE,
            );
        }
    }

    match sequencer.layout {
        SequencerLayout::AnnotatedCard => {
            if let Some(cell) = sequencer.cells.first() {
                let card = egui::Rect::from_min_max(
                    egui::pos2(
                        rect.left() + cell.relative_rect.left() * rect.width(),
                        rect.top() + cell.relative_rect.top() * rect.height(),
                    ),
                    egui::pos2(
                        rect.left() + cell.relative_rect.right() * rect.width(),
                        rect.top() + cell.relative_rect.bottom() * rect.height(),
                    ),
                );
                let radius = (rect.size().min_elem() * 0.018).clamp(0.0, 255.0) as u8;
                painter.rect_stroke(
                    card,
                    egui::CornerRadius::same(radius),
                    egui::Stroke::new((rect.size().min_elem() * 0.003).max(2.0), sequencer.accent),
                    egui::StrokeKind::Inside,
                );
                let title = if sequencer.annotation.trim().is_empty() {
                    "DÉTAIL"
                } else {
                    &sequencer.annotation
                };
                let badge = egui::Rect::from_min_size(
                    card.left_top() + egui::vec2(rect.width() * 0.035, rect.height() * 0.035),
                    egui::vec2((card.width() * 0.55).min(240.0).max(96.0), 28.0),
                );
                painter.rect_filled(
                    badge,
                    egui::CornerRadius::same(12),
                    egui::Color32::from_rgba_unmultiplied(7, 17, 27, 225),
                );
                painter.text(
                    badge.center(),
                    egui::Align2::CENTER_CENTER,
                    title,
                    egui::FontId::proportional(15.0),
                    egui::Color32::WHITE,
                );
            }
        }
        SequencerLayout::TimelineAxis => {
            let bar = egui::Rect::from_min_size(
                egui::pos2(
                    rect.left() + rect.width() * 0.05,
                    rect.bottom() - rect.height() * 0.08,
                ),
                egui::vec2(rect.width() * 0.9, (rect.height() * 0.012).max(6.0)),
            );
            painter.rect_filled(
                bar,
                egui::CornerRadius::same((bar.height() * 0.5) as u8),
                egui::Color32::from_rgba_unmultiplied(8, 17, 31, 220),
            );
            let progress = egui::Rect::from_min_size(
                bar.left_top(),
                egui::vec2(
                    bar.width() * sequencer.progress.clamp(0.0, 1.0),
                    bar.height(),
                ),
            );
            painter.rect_filled(
                progress,
                egui::CornerRadius::same((bar.height() * 0.5) as u8),
                sequencer.accent,
            );
            painter.text(
                egui::pos2(rect.right() - rect.width() * 0.05, bar.top() - 5.0),
                egui::Align2::RIGHT_BOTTOM,
                format!("{} / {}", sequencer.position, sequencer.total),
                egui::FontId::proportional((rect.height() * 0.018).clamp(12.0, 18.0)),
                egui::Color32::WHITE,
            );
        }
        _ => {}
    }
}

fn paint_texture_fit(
    painter: &egui::Painter,
    rect: egui::Rect,
    texture: &egui::TextureHandle,
    fit: MediaFitMode,
    animation: Option<PreviewAnimation>,
    flip_horizontal: bool,
) {
    if !rect.is_positive() {
        return;
    }
    let [width, height] = texture.size();
    if width == 0 || height == 0 {
        return;
    }
    let source_ratio = width as f32 / height as f32;
    let target_ratio = rect.width() / rect.height().max(1.0);
    let (base_rect, uv) = match fit {
        MediaFitMode::Contain => {
            let (width, height) = if source_ratio > target_ratio {
                (rect.width(), rect.width() / source_ratio)
            } else {
                (rect.height() * source_ratio, rect.height())
            };
            (
                egui::Rect::from_center_size(rect.center(), egui::vec2(width, height)),
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            )
        }
        MediaFitMode::Cover => {
            let uv = if source_ratio > target_ratio {
                let visible = target_ratio / source_ratio;
                egui::Rect::from_min_max(
                    egui::pos2((1.0 - visible) * 0.5, 0.0),
                    egui::pos2((1.0 + visible) * 0.5, 1.0),
                )
            } else {
                let visible = source_ratio / target_ratio;
                egui::Rect::from_min_max(
                    egui::pos2(0.0, (1.0 - visible) * 0.5),
                    egui::pos2(1.0, (1.0 + visible) * 0.5),
                )
            };
            (rect, uv)
        }
    };
    let animation = animation.unwrap_or_default();
    let center = base_rect.center()
        + egui::vec2(
            animation.position_x * rect.width(),
            animation.position_y * rect.height(),
        );
    let image_rect = egui::Rect::from_center_size(
        center,
        egui::vec2(
            base_rect.width() * animation.scale_x,
            base_rect.height() * animation.scale_y,
        ),
    );
    let mut mesh = egui::Mesh::with_texture(texture.id());
    mesh.add_rect_with_uv(image_rect, uv, egui::Color32::WHITE);
    if flip_horizontal {
        for vertex in &mut mesh.vertices {
            vertex.uv.x = uv.left() + uv.right() - vertex.uv.x;
        }
    }
    let rotation = egui::emath::Rot2::from_angle(animation.rotation_degrees.to_radians());
    if animation.rotation_degrees.abs() > f32::EPSILON {
        for vertex in &mut mesh.vertices {
            vertex.pos = center + rotation * (vertex.pos - center);
        }
    }
    let mut animated_painter = painter.clone();
    animated_painter.multiply_opacity(animation.opacity);
    animated_painter.add(mesh);
}

fn paint_texture_actual(painter: &egui::Painter, rect: egui::Rect, texture: &egui::TextureHandle) {
    if !rect.is_positive() {
        return;
    }
    let size = texture.size_vec2();
    if size.x <= 0.0 || size.y <= 0.0 {
        return;
    }
    let image_rect = egui::Rect::from_center_size(rect.center(), size);
    painter.image(
        texture.id(),
        image_rect,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
}

#[cfg(test)]
mod image_preview_tests {
    use super::*;
    use crate::editing_studio::ImageClip;

    #[test]
    fn native_preview_projects_static_image_sequencer_frames() {
        use crate::editing_studio::image_sequencer::{ImageSequencerInstance, SequencerSlot};
        use crate::editing_studio::{CompositionAsset, CompositionAssetKind};

        let mut composition = Composition::blank("project", "Sequencer test");
        composition.assets.push(CompositionAsset {
            asset_id: "image-asset".into(),
            kind: CompositionAssetKind::Image,
            name: "Image test.png".into(),
            path: "C:/fixture/image-test.png".into(),
            sha256: "a".repeat(64),
            duration_us: 1_000_000,
            width: 1280,
            height: 720,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        });
        composition
            .image_sequencers
            .push(ImageSequencerInstance::new(
                "sequencer-1",
                composition.tracks[0].track_id.clone(),
                0,
                1_000_000,
                vec![SequencerSlot::new(
                    "slot-1",
                    0,
                    Some("image-asset".into()),
                    1_000_000,
                )],
            ));
        let mut engine = NativePlaybackEngine::default();
        let context = egui::Context::default();
        let texture = context.load_texture(
            "sequencer-preview-image",
            egui::ColorImage::new([1, 1], vec![egui::Color32::WHITE]),
            egui::TextureOptions::LINEAR,
        );
        engine.image_textures.insert("image-asset".into(), texture);
        let result =
            engine.sync_composition(&context, None, &composition, 0, 200_000, true, None, 0);
        assert_eq!(result.0, 200_000);
        assert!(!result.1);
        assert_eq!(engine.preview_layers.len(), 1);
        assert!(engine.preview_layers[0].ready);
        let frame = engine.preview_layers[0].sequencer.as_ref().unwrap();
        assert_eq!(frame.position, 1);
        assert_eq!(frame.total, 1);
        assert_eq!(frame.cells.len(), 1);
    }

    #[test]
    fn native_sequencer_layouts_create_bounded_cell_rectangles() {
        let layouts = [
            SequencerLayout::FullBleed,
            SequencerLayout::DetailPair,
            SequencerLayout::CollageThree,
            SequencerLayout::SplitCompare,
            SequencerLayout::Filmstrip,
            SequencerLayout::AnnotatedCard,
            SequencerLayout::TimelineAxis,
        ];
        for layout in layouts {
            let cells = sequencer_cells_for_layout(layout, 1, 1920, 1080);
            assert!(!cells.is_empty(), "{layout:?} doit produire des cellules.");
            assert!(cells.iter().all(|(_, rect)| {
                rect.is_positive()
                    && rect.left() >= 0.0
                    && rect.top() >= 0.0
                    && rect.right() <= 1.0
                    && rect.bottom() <= 1.0
            }));
        }
    }

    #[test]
    fn native_image_preview_uses_the_clip_fit_mode() {
        let context = egui::Context::default();
        let texture = context.load_texture(
            "fit-mode-test-image",
            egui::ColorImage::new([1, 1], vec![egui::Color32::WHITE]),
            egui::TextureOptions::LINEAR,
        );
        let mut composition = Composition::blank("project", "Fit image test");
        let track_id = composition.tracks[0].track_id.clone();
        composition.image_clips.push(ImageClip {
            clip_id: "image-1".into(),
            asset_id: "asset-1".into(),
            track_id,
            start_us: 0,
            duration_us: 1_000_000,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
        composition
            .set_media_fit_mode("image-1", MediaFitMode::Cover)
            .unwrap();

        let mut engine = NativePlaybackEngine::default();
        engine.image_textures.insert("asset-1".into(), texture);
        engine.compose_preview_layers(&composition, 0, None);

        assert_eq!(engine.preview_layers.len(), 1);
        assert_eq!(engine.preview_layers[0].fit_mode, MediaFitMode::Cover);
    }

    #[test]
    fn native_playback_does_not_abort_when_sequencer_has_unrendered_styles() {
        use crate::editing_studio::image_sequencer::{ImageSequencerInstance, SequencerSlot};

        let mut composition = Composition::blank("project", "Legacy sequencer playback");
        let mut instance = ImageSequencerInstance::new(
            "sequencer-legacy",
            composition.tracks[0].track_id.clone(),
            0,
            1_000_000,
            vec![SequencerSlot::new("slot-1", 0, None, 1_000_000)],
        );
        instance.motion_style = "cinematic_push".into();
        instance.transition_style = "soft_dissolve".into();
        instance.effect_style = "story_contrast".into();
        composition.add_image_sequencer(instance).unwrap();

        let mut engine = NativePlaybackEngine::default();
        let context = egui::Context::default();
        let (time_us, _) =
            engine.sync_composition(&context, None, &composition, 0, 250_000, true, None, 0);

        assert_eq!(time_us, 250_000);
        assert!(
            engine
                .error
                .as_deref()
                .is_none_or(|error| !error.contains("séquenceur"))
        );
        assert_eq!(engine.preview_layers.len(), 1);
        assert!(engine.preview_layers[0].sequencer.is_some());
    }
}

/// Valeurs composées des animations texte (`text_audio.animations`) pour un
/// clip à un instant donné. Identité quand aucune animation n'est posée.
#[derive(Clone, Copy)]
struct TextAnimationSample {
    position_x: f32,
    position_y: f32,
    scale_x: f32,
    scale_y: f32,
    rotation_degrees: f32,
    opacity: f32,
    reveal_progress: f32,
}

impl TextAnimationSample {
    fn identity() -> Self {
        Self {
            position_x: 0.0,
            position_y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation_degrees: 0.0,
            opacity: 1.0,
            reveal_progress: 1.0,
        }
    }
}

fn animation_key_value(
    animation: &TextAnimation,
    start_us: i64,
    time_us: i64,
    fps: f64,
    property: TextAnimationProperty,
    fallback: f32,
) -> f32 {
    let mut keys = animation
        .keys
        .iter()
        .filter(|key| key.property == property)
        .collect::<Vec<_>>();
    if keys.is_empty() {
        return fallback;
    }
    keys.sort_by_key(|key| key.frame);
    let frame = (time_us.saturating_sub(start_us).max(0) as f64 * fps / 1_000_000.0) as f32;
    if frame <= keys[0].frame as f32 {
        return keys[0].value;
    }
    let last = keys[keys.len() - 1];
    if frame >= last.frame as f32 {
        return last.value;
    }
    for pair in keys.windows(2) {
        let (left, right) = (pair[0], pair[1]);
        if frame < right.frame as f32 {
            let span = (right.frame as f32 - left.frame as f32).max(1.0);
            let progress = ((frame - left.frame as f32) / span).clamp(0.0, 1.0);
            let eased = match left.interpolation.as_str() {
                "hold" => 0.0,
                "cubic_bezier" => progress * progress * (3.0 - 2.0 * progress),
                _ => progress,
            };
            return left.value + (right.value - left.value) * eased;
        }
    }
    last.value
}

fn text_animation_start_us(
    composition: &Composition,
    clip: &TextClip,
    animation: &TextAnimation,
) -> i64 {
    let Some(target_id) = animation.target_id.as_deref() else {
        return clip.start_us;
    };
    if animation.target == TextAnimationTarget::Block {
        return clip.start_us;
    }
    composition
        .text_audio
        .passages
        .iter()
        .filter(|passage| {
            passage
                .linked_clip_ids
                .iter()
                .chain(&passage.source_clip_ids)
                .any(|linked| linked == &clip.clip_id)
        })
        .flat_map(|passage| passage.tokens.iter())
        .filter(|token| {
            if animation.target == TextAnimationTarget::Group {
                token.group_id.as_deref() == Some(target_id)
            } else {
                token.token_id == target_id
            }
        })
        .map(|token| token.start_us)
        .min()
        .unwrap_or(clip.start_us)
}

fn text_animation_sample(
    composition: &Composition,
    clip: &TextClip,
    time_us: i64,
) -> TextAnimationSample {
    let mut sample = TextAnimationSample::identity();
    let fps = f64::from(composition.fps_num) / f64::from(composition.fps_den.max(1));
    for animation in composition
        .text_audio
        .animations
        .iter()
        .filter(|animation| animation.clip_id == clip.clip_id)
    {
        let start_us = text_animation_start_us(composition, clip, animation);
        let value = |property, fallback| {
            animation_key_value(animation, start_us, time_us, fps, property, fallback)
        };
        sample.position_x += value(TextAnimationProperty::PositionX, 0.0);
        sample.position_y += value(TextAnimationProperty::PositionY, 0.0);
        sample.rotation_degrees += value(TextAnimationProperty::RotationDegrees, 0.0);
        sample.scale_x *= value(TextAnimationProperty::ScaleX, 1.0);
        sample.scale_y *= value(TextAnimationProperty::ScaleY, 1.0);
        sample.opacity *= value(TextAnimationProperty::Opacity, 1.0);
        sample.reveal_progress *= value(TextAnimationProperty::RevealProgress, 1.0);
    }
    sample.opacity = sample.opacity.clamp(0.0, 1.0);
    sample.reveal_progress = sample.reveal_progress.clamp(0.0, 1.0);
    sample.scale_x = sample.scale_x.clamp(0.0, 20.0);
    sample.scale_y = sample.scale_y.clamp(0.0, 20.0);
    sample
}

/// Police du texte natif : la famille grasse du Studio quand elle est liée,
/// sinon la police proportionnelle d'egui (aucune famille non liée).
fn text_painter_font(painter: &egui::Painter, size: f32, bold: bool) -> egui::FontId {
    if bold {
        let family = egui::FontFamily::Name("studio-bold".into());
        if painter
            .ctx()
            .fonts(|fonts| fonts.families().contains(&family))
        {
            return egui::FontId::new(size, family);
        }
    }
    egui::FontId::proportional(size)
}

fn fit_text_font_size(
    painter: &egui::Painter,
    text: &str,
    requested_size: f32,
    bold: bool,
    color: egui::Color32,
    max_width: f32,
) -> f32 {
    if !max_width.is_finite() || max_width <= 1.0 {
        return requested_size;
    }
    let measured = painter
        .layout_no_wrap(
            text.to_owned(),
            text_painter_font(painter, requested_size, bold),
            color,
        )
        .size()
        .x;
    if measured <= max_width || measured <= 1.0 {
        requested_size
    } else {
        (requested_size * max_width / measured).max(1.0)
    }
}

fn paint_text_clip(
    painter: &egui::Painter,
    rect: egui::Rect,
    composition: &Composition,
    time_us: i64,
    clip: &TextClip,
    draw_text: bool,
    code_motion_cache_covers: bool,
) {
    let animation = preview_animation(composition, &clip.clip_id, clip.start_us, time_us);
    let box_style = clip.box_style.as_ref();
    let motion_pattern = box_style.and_then(|style| style.procedural_pattern.as_deref());
    // Les réglages `Style & Cadre` et les recettes ne s'appliquent qu'aux clips
    // texte natifs : un gabarit motion ou un quiz garde son rendu historique.
    let native_text = box_style.is_none();
    let treatment = native_text
        .then(|| {
            composition
                .text_audio
                .treatments
                .iter()
                .find(|item| item.clip_id == clip.clip_id)
        })
        .flatten();
    let text_sample = if native_text {
        text_animation_sample(composition, clip, time_us)
    } else {
        TextAnimationSample::identity()
    };
    let scale_x = animation.scale_x * text_sample.scale_x;
    let scale_y = animation.scale_y * text_sample.scale_y;
    // Un gabarit motion porte des tailles en pixels de composition : sa police suit
    // l'échelle du moniteur. Les clips existants gardent l'échelle historique, sinon le
    // lecteur natif des quiz se met à diverger de tout ce qui a été livré jusqu'ici.
    let view_scale = if motion_pattern.is_some()
        || box_style.is_some_and(|style| {
            style.vector_rig.is_some() || style.html_widget.is_some() || style.code_motion.is_some()
        }) {
        (rect.width() / composition.width.max(1) as f32).max(0.0001)
    } else {
        1.0
    };
    let font_scale = (scale_x * scale_y).sqrt() * view_scale;
    let x = rect.left()
        + rect.width() * (clip.x_percent.clamp(0.0, 100.0) / 100.0 + animation.position_x)
        + text_sample.position_x * view_scale;
    let y = rect.top()
        + rect.height() * (clip.y_percent.clamp(0.0, 100.0) / 100.0 + animation.position_y)
        + text_sample.position_y * view_scale;
    let anchor = egui::pos2(x, y);
    let color = color_from_hex(&clip.color_hex).unwrap_or(egui::Color32::WHITE);
    let is_bold = clip.bold || treatment.is_some_and(|treatment| treatment.font_weight >= 600);
    let mut animated_painter = painter.clone();
    animated_painter.multiply_opacity(animation.opacity * text_sample.opacity);
    let elapsed_us = time_us.saturating_sub(clip.start_us).max(0);
    let progress = (elapsed_us as f32 / clip.duration_us.max(1) as f32).clamp(0.0, 1.0);
    let intro_progress =
        (elapsed_us as f32 / (clip.duration_us as f32 * 0.45).max(400_000.0)).clamp(0.0, 1.0);
    let display_text = motion_pattern
        .and_then(|pattern| motion_painter::animated_text(pattern, &clip.text, intro_progress))
        .unwrap_or_else(|| clip.text.clone());
    let requested_font_size = (clip.font_size_px * font_scale).max(1.0);
    let available_text_width = box_style
        .and_then(|style| style.width_percent)
        .map(|percent| {
            let styled_width = rect.width() * percent.clamp(0.0, 100.0) / 100.0 * scale_x;
            let canvas_width = match clip.alignment {
                TextAlignment::Left => rect.right() - x,
                TextAlignment::Center => 2.0 * (x - rect.left()).min(rect.right() - x),
                TextAlignment::Right => x - rect.left(),
            };
            let padding = box_style
                .and_then(|style| style.padding_x_px)
                .unwrap_or(0.0)
                * view_scale
                * scale_x
                * 2.0;
            styled_width.min(canvas_width.max(0.0)) - padding
        });
    let font = draw_text.then(|| {
        let font_size = available_text_width.map_or(requested_font_size, |width| {
            fit_text_font_size(
                painter,
                &display_text,
                requested_font_size,
                is_bold,
                color,
                width,
            )
        });
        text_painter_font(painter, font_size, is_bold)
    });
    let wrap_width = treatment.map(|treatment| {
        rect.width() * treatment.max_width_percent.clamp(20.0, 100.0) / 100.0 * view_scale
    });
    let galley = font.map(|font| match (treatment, wrap_width) {
        (Some(treatment), Some(width)) if treatment.wrap && width > 1.0 => {
            painter.layout(display_text, font.clone(), color, width)
        }
        _ => painter.layout_no_wrap(display_text, font, color),
    });
    let content_size = galley
        .as_ref()
        .map_or(egui::Vec2::ZERO, |galley| galley.size());
    if let Some(style) = box_style {
        let width = style
            .width_percent
            .map(|percent| rect.width() * percent.clamp(0.0, 100.0) / 100.0 * scale_x)
            .unwrap_or(
                content_size.x + style.padding_x_px.unwrap_or(14.0) * view_scale * scale_x * 2.0,
            );
        let height = style
            .height_percent
            .map(|percent| rect.height() * percent.clamp(0.0, 100.0) / 100.0 * scale_y)
            .unwrap_or(
                content_size.y + style.padding_y_px.unwrap_or(8.0) * view_scale * scale_y * 2.0,
            );
        let box_rect = egui::Rect::from_center_size(anchor, egui::vec2(width, height));
        if style.code_motion.is_some() {
            if !code_motion_cache_covers && let Some(code_motion) = style.code_motion.as_ref() {
                vector_rig_painter::paint_code_motion_placeholder(
                    &animated_painter,
                    box_rect,
                    code_motion,
                    color,
                    clip.start_us,
                    clip.start_us.saturating_add(clip.duration_us),
                );
            }
        } else if let Some(rig) = style.vector_rig.as_ref() {
            vector_rig_painter::paint_vector_rig(
                &animated_painter,
                box_rect,
                rig,
                style,
                color,
                progress,
                intro_progress,
            );
        } else if let Some(widget) = style.html_widget.as_ref() {
            vector_rig_painter::paint_html_widget_placeholder(
                &animated_painter,
                box_rect,
                widget,
                color,
            );
        } else if let Some(pattern) = motion_pattern {
            motion_painter::paint(
                &animated_painter,
                box_rect,
                pattern,
                style,
                color,
                &clip.text,
                progress,
                intro_progress,
            );
        } else if let Some(pattern) = style.procedural_flag_pattern.as_deref() {
            paint_procedural_flag(&animated_painter, box_rect, pattern);
        } else if let Some(background) = style
            .background_color_hex
            .as_deref()
            .and_then(color_from_hex)
        {
            animated_painter.rect_filled(
                box_rect,
                egui::CornerRadius::same(
                    (style.corner_radius_px.unwrap_or(0.0) * font_scale).clamp(0.0, 255.0) as u8,
                ),
                background,
            );
        } else if !draw_text
            && motion_pattern.is_none()
            && style.procedural_flag_pattern.is_none()
            && style.vector_rig.is_none()
            && style.html_widget.is_none()
            && let Some(fill) = color_from_hex(&clip.color_hex)
        {
            animated_painter.rect_filled(
                box_rect,
                egui::CornerRadius::same(
                    (style.corner_radius_px.unwrap_or(0.0) * font_scale).clamp(0.0, 255.0) as u8,
                ),
                fill,
            );
        }
        let border = motion_pattern
            .is_none()
            .then(|| style.border_color_hex.as_deref().and_then(color_from_hex))
            .flatten();
        if let Some(border) = border {
            animated_painter.rect_stroke(
                box_rect,
                egui::CornerRadius::same(
                    (style.corner_radius_px.unwrap_or(0.0) * font_scale).clamp(0.0, 255.0) as u8,
                ),
                egui::Stroke::new(style.border_width_px.unwrap_or(1.0) * font_scale, border),
                egui::StrokeKind::Inside,
            );
        }
    }
    if !draw_text || box_style.is_some_and(|style| style.code_motion.is_some()) {
        return;
    }
    let Some(galley) = galley else {
        return;
    };
    let offset = match clip.alignment {
        TextAlignment::Left => egui::vec2(0.0, -galley.size().y * 0.5),
        TextAlignment::Center => egui::vec2(-galley.size().x * 0.5, -galley.size().y * 0.5),
        TextAlignment::Right => egui::vec2(-galley.size().x, -galley.size().y * 0.5),
    };
    let tilt_degrees = motion_pattern
        .and_then(motion_painter::text_angle_degrees)
        .unwrap_or(0.0);
    let angle =
        (animation.rotation_degrees + tilt_degrees + text_sample.rotation_degrees).to_radians();
    let text_pos = anchor + offset;

    if let Some(treatment) = treatment {
        let padding = treatment
            .background
            .as_ref()
            .map(|background| (background.padding_x_px, background.padding_y_px))
            .or_else(|| {
                treatment
                    .frame
                    .as_ref()
                    .map(|frame| (frame.padding_px, frame.padding_px))
            })
            .unwrap_or((0.0, 0.0));
        let bounds = egui::Rect::from_min_size(text_pos, galley.size());
        let shape_rect = bounds.expand2(egui::vec2(padding.0 * view_scale, padding.1 * view_scale));
        let shape_radius = treatment
            .background
            .as_ref()
            .map(|background| background.radius_px)
            .or_else(|| treatment.frame.as_ref().map(|frame| frame.radius_px))
            .unwrap_or(0.0);
        let corner = egui::CornerRadius::same((shape_radius * view_scale).clamp(0.0, 255.0) as u8);
        if let Some(background) = treatment.background.as_ref()
            && let Some(fill) = color_from_hex(&background.color_hex)
        {
            animated_painter.rect_filled(shape_rect, corner, fill);
        }
        if let Some(frame) = treatment.frame.as_ref()
            && let Some(stroke_color) = color_from_hex(&frame.color_hex)
        {
            animated_painter.rect_stroke(
                shape_rect,
                corner,
                egui::Stroke::new((frame.width_px * view_scale).max(0.5), stroke_color),
                egui::StrokeKind::Inside,
            );
        }

        // Révélation : volet horizontal sur le bloc, comme le moteur Web.
        let reveal = text_sample.reveal_progress.clamp(0.0, 1.0);
        let reveal_area = if treatment.background.is_some() || treatment.frame.is_some() {
            shape_rect
        } else {
            bounds
        };
        if reveal < 1.0 {
            let wiped = egui::Rect::from_min_max(
                reveal_area.left_top(),
                egui::pos2(
                    reveal_area.left() + reveal_area.width() * reveal,
                    reveal_area.bottom(),
                ),
            );
            animated_painter.set_clip_rect(wiped.intersect(animated_painter.clip_rect()));
        }

        let paint_galley = |painter: &egui::Painter, shift: egui::Vec2, color: egui::Color32| {
            painter.add(
                egui::epaint::TextShape::new(text_pos + shift, galley.clone(), color)
                    .with_angle(angle),
            );
        };

        if let Some(shadow) = treatment.shadow.as_ref()
            && let Some(shadow_color) = color_from_hex(&shadow.color_hex)
        {
            let soft = egui::Color32::from_rgba_unmultiplied(
                shadow_color.r(),
                shadow_color.g(),
                shadow_color.b(),
                (255.0 * (0.45 - (shadow.blur_px / 128.0).min(0.35))).clamp(40.0, 115.0) as u8,
            );
            paint_galley(
                &animated_painter,
                egui::vec2(
                    shadow.offset_x_px * view_scale,
                    shadow.offset_y_px * view_scale,
                ),
                soft,
            );
        }

        if let Some(outline) = treatment.outline.as_ref()
            && let Some(outline_color) = color_from_hex(&outline.color_hex)
        {
            let radius = (outline.width_px * view_scale * 0.5).max(0.5);
            for (dx, dy) in [
                (1.0, 0.0),
                (-1.0, 0.0),
                (0.0, 1.0),
                (0.0, -1.0),
                (std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2),
                (std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2),
                (-std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2),
                (-std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2),
            ] {
                paint_galley(
                    &animated_painter,
                    egui::vec2(dx * radius, dy * radius),
                    outline_color,
                );
            }
        }
    }

    let text_shape = egui::epaint::TextShape::new(text_pos, galley, color).with_angle(angle);
    animated_painter.add(text_shape);
}

fn paint_procedural_flag(painter: &egui::Painter, rect: egui::Rect, pattern: &str) {
    let (colors, vertical, star_color) = match pattern {
        "ghana" => (
            [
                egui::Color32::from_rgb(214, 74, 81),
                egui::Color32::from_rgb(243, 200, 75),
                egui::Color32::from_rgb(60, 170, 109),
            ],
            false,
            Some(egui::Color32::from_rgb(24, 32, 51)),
        ),
        "senegal" => (
            [
                egui::Color32::from_rgb(21, 132, 71),
                egui::Color32::from_rgb(244, 216, 61),
                egui::Color32::from_rgb(217, 71, 79),
            ],
            true,
            Some(egui::Color32::from_rgb(21, 132, 71)),
        ),
        "nigeria" => (
            [
                egui::Color32::from_rgb(22, 131, 75),
                egui::Color32::from_rgb(247, 247, 239),
                egui::Color32::from_rgb(22, 131, 75),
            ],
            true,
            None,
        ),
        _ => return,
    };
    for (index, color) in colors.into_iter().enumerate() {
        let third = index as f32 / 3.0;
        let next = (index + 1) as f32 / 3.0;
        let stripe = if vertical {
            egui::Rect::from_min_max(
                egui::pos2(rect.left() + rect.width() * third, rect.top()),
                egui::pos2(rect.left() + rect.width() * next, rect.bottom()),
            )
        } else {
            egui::Rect::from_min_max(
                egui::pos2(rect.left(), rect.top() + rect.height() * third),
                egui::pos2(rect.right(), rect.top() + rect.height() * next),
            )
        };
        painter.rect_filled(stripe, egui::CornerRadius::ZERO, color);
    }
    if let Some(star_color) = star_color {
        let center = rect.center();
        let outer = rect.width().min(rect.height()) * 0.18;
        let inner = outer * 0.42;
        let points = (0..10)
            .map(|index| {
                let radius = if index % 2 == 0 { outer } else { inner };
                let angle =
                    -std::f32::consts::FRAC_PI_2 + index as f32 * std::f32::consts::PI / 5.0;
                center + egui::vec2(angle.cos() * radius, angle.sin() * radius)
            })
            .collect();
        painter.add(egui::Shape::convex_polygon(
            points,
            star_color,
            egui::Stroke::NONE,
        ));
    }
}

fn color_from_hex(value: &str) -> Option<egui::Color32> {
    parse_color(value).map(|[r, g, b]| egui::Color32::from_rgb(r, g, b))
}

fn seconds_arg(time_us: i64) -> String {
    format!("{:.6}", time_us.max(0) as f64 / 1_000_000.0)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, mpsc};

    use super::{
        AudioPlanCancellation, AudioWindow, NativePlaybackEngine, lower_video_for_quiz,
        paint_texture_fit, preview_animation, review_audio_plan_signature, video_preview_animation,
    };
    use crate::editing_studio::{
        AnimationProperty, CanvasBackgroundMode, ClipVisualVariation, ClipVisualVariations,
        Composition, CompositionKeyframe, KeyframeInterpolation, QuizClip, TextAlignment, TextClip,
        VideoClip,
    };
    use eframe::egui;

    #[test]
    fn review_audio_signature_changes_when_media_hash_changes() {
        let first = review_audio_plan_signature("version-1", "sha-a");
        let replaced = review_audio_plan_signature("version-1", "sha-b");

        assert_ne!(first, replaced);
    }

    #[test]
    fn seeking_outside_an_inflight_audio_window_cancels_that_worker() {
        let mut engine = NativePlaybackEngine::default();
        let cancel = Arc::new(AudioPlanCancellation::default());
        let (_sender, receiver) = mpsc::channel();
        engine.audio_plan_rx = Some(receiver);
        engine.audio_plan_cancel = Some(cancel.clone());
        engine.audio_plan_loading = true;
        engine.audio_plan_attempted_window = Some(AudioWindow {
            start_us: 0,
            end_us: 10,
        });

        engine.cancel_audio_plan_if_window_missed(10);

        assert!(cancel.is_cancelled());
        assert!(!engine.audio_plan_loading);
        assert!(engine.audio_plan_rx.is_none());
        assert!(engine.audio_plan_attempted_window.is_none());
    }

    #[test]
    fn native_quiz_preview_evaluates_opacity_position_and_scale_keyframes() {
        let mut composition = Composition::blank("project", "Animation Quiz");
        composition.width = 1920;
        composition.height = 1080;
        composition.text_clips.push(TextClip {
            clip_id: "quiz-question".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 1_000_000,
            text: "Question animée".into(),
            font_size_px: 64.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: None,
        });
        for (keyframe_id, property, frame, value) in [
            ("opacity-start", AnimationProperty::Opacity, 0, 0.0),
            ("opacity-end", AnimationProperty::Opacity, 9, 1.0),
            ("position-start", AnimationProperty::PositionY, 0, 18.0),
            ("position-end", AnimationProperty::PositionY, 9, 0.0),
            ("scale-start", AnimationProperty::ScaleX, 0, 0.92),
            ("scale-end", AnimationProperty::ScaleX, 9, 1.0),
        ] {
            composition.keyframes.push(CompositionKeyframe {
                keyframe_id: keyframe_id.into(),
                clip_id: "quiz-question".into(),
                property,
                frame,
                value,
                interpolation: KeyframeInterpolation::Linear,
            });
        }

        let middle = preview_animation(&composition, "quiz-question", 0, 150_000);
        assert!((middle.opacity - 0.5).abs() < 0.001);
        assert!((middle.position_y - 9.0 / 1080.0).abs() < 0.0001);
        assert!((middle.scale_x - 0.96).abs() < 0.001);
        assert_eq!(
            preview_animation(&composition, "quiz-question", 0, 300_000).opacity,
            1.0
        );
    }

    #[test]
    fn native_quiz_overlay_is_painted_when_the_motion_cache_is_active() {
        let context = egui::Context::default();
        let mut composition = Composition::blank("project", "Quiz sur cache motion");
        composition.width = 1080;
        composition.height = 1920;
        let track_id = composition.tracks[0].track_id.clone();
        let draft = crate::quiz_video::Draft::for_country("ghana");
        let quiz = QuizClip::from_draft("quiz-clip".into(), track_id, 0, draft);
        composition.quiz_clips.push(quiz);
        composition
            .set_canvas_background_mode("quiz-clip", CanvasBackgroundMode::Blur)
            .unwrap();
        let mut engine = NativePlaybackEngine::default();
        engine.active_cached_composition = true;
        let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(540.0, 960.0));
        let output = context.run(
            egui::RawInput {
                screen_rect: Some(viewport),
                ..Default::default()
            },
            |ctx| {
                engine.paint_composition(
                    &ctx.layer_painter(egui::LayerId::background()),
                    viewport,
                    &composition,
                    4_000_000,
                    None,
                );
            },
        );
        assert!(!output.shapes.is_empty());
    }

    #[test]
    fn quiz_blur_uses_the_nearest_visible_active_video_below_its_track() {
        let mut composition = Composition::blank("quiz-blur-source", "Quiz avec fond vidéo");
        let lower_track_id = composition.tracks[0].track_id.clone();
        let middle_track_id = composition.add_track().unwrap();
        let quiz_track_id = composition.add_track().unwrap();
        composition.video_clips = vec![
            VideoClip {
                clip_id: "lower-video".into(),
                asset_id: "lower-asset".into(),
                track_id: lower_track_id.clone(),
                start_us: 0,
                source_in_us: 0,
                duration_us: 4_000_000,
            },
            VideoClip {
                clip_id: "middle-video".into(),
                asset_id: "middle-asset".into(),
                track_id: middle_track_id.clone(),
                start_us: 1_000_000,
                source_in_us: 0,
                duration_us: 4_000_000,
            },
        ];
        let quiz = QuizClip::from_draft(
            "quiz-clip".into(),
            quiz_track_id.clone(),
            0,
            crate::quiz_video::Draft::default(),
        );

        assert_eq!(
            lower_video_for_quiz(&composition, &quiz, 2_000_000, None)
                .map(|video| video.clip_id.as_str()),
            Some("middle-video")
        );
        composition
            .tracks
            .iter_mut()
            .find(|track| track.track_id == middle_track_id)
            .unwrap()
            .visible = false;
        assert_eq!(
            lower_video_for_quiz(&composition, &quiz, 2_000_000, None)
                .map(|video| video.clip_id.as_str()),
            Some("lower-video")
        );
        assert!(lower_video_for_quiz(&composition, &quiz, 5_000_000, None).is_none());
        assert!(
            lower_video_for_quiz(&composition, &quiz, 2_000_000, Some(&quiz_track_id)).is_none()
        );
    }

    #[test]
    fn native_video_preview_applies_crop_and_slow_zoom() {
        let mut composition = Composition::blank("project", "Variations vidéo");
        composition.video_clips.push(VideoClip {
            clip_id: "video-1".into(),
            asset_id: "video-asset".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 1_000_000,
        });
        composition.clip_visual_variations.insert(
            "video-1".into(),
            ClipVisualVariations {
                flip_horizontal: true,
                reframe_crop: true,
                slow_zoom: true,
                subtle_look: true,
            },
        );

        let halfway = video_preview_animation(&composition, "video-1", 0, 1_000_000, 500_000);
        assert!((halfway.scale_x - 1.066).abs() < 0.001);
        assert!(
            composition.clip_variation_is_enabled("video-1", ClipVisualVariation::FlipHorizontal)
        );
    }

    #[test]
    fn native_video_preview_mirror_reverses_texture_u_coordinates() {
        let context = eframe::egui::Context::default();
        let texture = context.load_texture(
            "mirror-preview-test",
            eframe::egui::ColorImage::new([1, 1], vec![eframe::egui::Color32::WHITE]),
            eframe::egui::TextureOptions::LINEAR,
        );
        let output = context.run(eframe::egui::RawInput::default(), |context| {
            let painter = context.layer_painter(eframe::egui::LayerId::new(
                eframe::egui::Order::Foreground,
                eframe::egui::Id::new("mirror-preview-test"),
            ));
            paint_texture_fit(
                &painter,
                eframe::egui::Rect::from_min_size(
                    eframe::egui::Pos2::ZERO,
                    eframe::egui::vec2(1.0, 1.0),
                ),
                &texture,
                crate::editing_studio::MediaFitMode::Contain,
                None,
                true,
            );
        });
        let mesh = output
            .shapes
            .into_iter()
            .find_map(|shape| match shape.shape {
                eframe::egui::Shape::Mesh(mesh) => Some(mesh),
                _ => None,
            })
            .expect("the preview should emit a textured mesh");
        assert!((mesh.vertices[0].uv.x - 1.0).abs() < f32::EPSILON);
        assert!((mesh.vertices[1].uv.x).abs() < f32::EPSILON);
    }
}
