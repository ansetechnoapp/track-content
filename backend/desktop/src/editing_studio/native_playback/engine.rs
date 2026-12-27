use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    hash::{Hash, Hasher},
    io::Read,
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

use super::{
    AUDIO_SEGMENT_DURATION_US, AsyncClipDecoder, AudioClipMix, AudioDuckingMix, AudioMeterReadout,
    AudioMixPlan, AudioOutput, AudioPlanMemoryBudget, AudioSampleSegment, AudioSegmentCache,
    AudioWindow, MotionCacheEntry, MotionCacheEvent, VideoDecodeRequest, preview_dimensions,
};
use crate::editing_studio::{
    AudioClipKind, CanvasBackgroundMode, Composition, CompositionAsset,
};
#[cfg(test)]
use crate::editing_studio::{AnimationProperty, evaluate_property};

const PREFETCH_LEAD_US: i64 = 1_500_000;
const MAX_PREVIEW_VIDEO_DECODERS: usize = 8;
const MAX_AUDIO_SEGMENT_BYTES: usize = 10 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg(test)]
struct PreviewAnimation {
    position_x: f32,
    position_y: f32,
    scale_x: f32,
    scale_y: f32,
    rotation_degrees: f32,
    opacity: f32,
}

#[cfg(test)]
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
}

#[derive(Default)]
pub struct NativePlaybackEngine {
    audio_output: Option<AudioOutput>,
    audio_init_attempted: bool,
    master_volume: Option<f32>,
    master_muted: bool,
    monitor_mono: bool,
    monitor_dim: bool,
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
    current_time_us: i64,
    current_playing: bool,
    seek_generation: u64,
    fallback_started_at: Option<Instant>,
    fallback_base_us: i64,
    audio_error: Option<String>,
    error: Option<String>,
    last_frame_ready: bool,
}

impl NativePlaybackEngine {
    pub fn current_time_us(&mut self) -> i64 {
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

    pub fn is_loading(&self) -> bool {
        if self.audio_error.is_some() || self.error.is_some() {
            return false;
        }
        (self.audio_plan_loading
            && !self
                .audio_plan_window
                .is_some_and(|window| window.contains(self.current_time_us)))
            || !self.last_frame_ready
    }

    pub fn set_master_volume(&mut self, volume: f32) {
        self.master_volume = Some(volume.clamp(0.0, 1.0));
        self.apply_master_gain();
    }

    /// Niveau d'écoute courant : la console doit montrer ce que le moteur applique,
    /// pas un curseur qui repart à zéro à chaque frame.
    pub fn master_volume(&self) -> f32 {
        self.master_volume.unwrap_or(1.0)
    }

    pub fn set_master_muted(&mut self, muted: bool) {
        self.master_muted = muted;
        self.apply_master_gain();
    }

    pub fn master_muted(&self) -> bool {
        self.master_muted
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
    pub fn set_monitor_mono(&mut self, enabled: bool) {
        self.monitor_mono = enabled;
        self.apply_monitor_settings();
    }

    /// État courant de l’écoute mono, pour que la capsule de l’interface montre
    /// ce que le moteur fait vraiment.
    pub fn monitor_mono_enabled(&self) -> bool {
        self.monitor_mono
    }

    /// Écoute atténuée de 12 dB pour juger l'équilibre à bas volume.
    pub fn set_monitor_dim(&mut self, enabled: bool) {
        self.monitor_dim = enabled;
        self.apply_monitor_settings();
    }

    pub fn monitor_dim_enabled(&self) -> bool {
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
    pub fn meter_readout(&self) -> AudioMeterReadout {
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

    pub fn set_position(&mut self, time_us: i64, playing: bool) {
        let time_us = time_us.max(0);
        self.fallback_base_us = time_us;
        self.fallback_started_at = playing.then(Instant::now);
        self.current_time_us = time_us;
        self.current_playing = playing;
        if let Some(audio) = &self.audio_output {
            audio.set_position(time_us, playing);
        }
    }

    pub fn pause_at_current_time(&mut self) -> i64 {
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

    pub fn clear_active_media(&mut self) {
        self.pause_at_current_time();
        self.media_signature = None;
        self.cancel_motion_cache();
        self.active_cached_composition = false;
        self.set_audio_plan_target(None);
        self.video_decoders.clear();
        self.last_frame_ready = false;
        self.error = None;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sync_composition(
        &mut self,
        wakeup: &crate::host_window::HostWakeup,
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
                        self.media_signature = Some(media_signature.clone());
            self.last_frame_ready = false;
            self.error = None;
            self.cancel_motion_cache();
            self.active_cached_composition = false;
            self.start_motion_cache(composition, edit_revision, solo_track_id);
        }
        self.poll_motion_cache(wakeup);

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

        if let (Some(cache_key), Some(cache_path), Some((cache_start_us, cache_end_us))) = (
            cached_motion_key.as_deref(),
            cached_motion_path.as_deref(),
            cached_motion_range,
        ) && render_time_us >= cache_start_us
            && render_time_us < cache_end_us
        {
            if !self.active_cached_composition {
                        self.active_cached_composition = true;
                self.last_frame_ready = false;
            }
            self.sync_cached_motion_preview(
                wakeup,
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
            }
            return (self.current_time_us(), self.is_loading());
        }
        if self.active_cached_composition {
            self.video_decoders.clear();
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
        {
            self.last_frame_ready = true;
        } else if self.video_decoders.is_empty() {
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







    fn cancel_motion_cache(&mut self) {
        if let Some(cache) = self.motion_cache.take() {
            cache.cancel.store(true, Ordering::Release);
        }
        self.motion_cache_status = None;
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
                });
            }
            Err(error) => {
                self.motion_cache_status = Some(format!("Cache motion indisponible : {error}"));
            }
        }
    }

    fn poll_motion_cache(&mut self, wakeup: &crate::host_window::HostWakeup) {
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
                    }
                    self.motion_cache_status = Some("Vérification du cache motion…".to_owned());
                }
                MotionCacheEvent::Progress(status) => {
                    self.motion_cache_status = Some(status);
                    wakeup.request_repaint_after(std::time::Duration::from_millis(250));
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
                    wakeup.request_repaint();
                }
                MotionCacheEvent::Finished(Err(error)) => {
                    let status = format!("Cache motion indisponible : {error}");
                    if let Some(cache) = self.motion_cache.as_mut() {
                        cache.receiver = None;
                    }
                    self.motion_cache_status = Some(status);
                    wakeup.request_repaint();
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn sync_cached_motion_preview(
        &mut self,
        _wakeup: &crate::host_window::HostWakeup,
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
    }

    fn update_ffmpeg(&mut self, ffmpeg: Option<&Path>) {
        let next = ffmpeg.map(Path::to_path_buf);
        if self.ffmpeg != next {
            self.ffmpeg = next;
            self.set_audio_plan_target(None);
            self.cancel_motion_cache();
            self.video_decoders.clear();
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
            let (source_at_us, _start_timeline_us) = if is_resuming_prefetch {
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
    }
}



impl Drop for NativePlaybackEngine {
    fn drop(&mut self) {
        self.cancel_audio_plan_worker();
        self.cancel_motion_cache();
    }
}

#[cfg(test)]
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



#[cfg(test)]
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

#[cfg(test)]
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





#[cfg(test)]
mod image_preview_tests {
    use super::*;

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
        let wakeup = crate::host_window::HostWakeup::noop();
        let (time_us, _) =
            engine.sync_composition(&wakeup, None, &composition, 0, 250_000, true, None, 0);

        // Sans carte son (CI), l’horloge de secours a déjà avancé un peu à la relecture.
        assert!((250_000..1_000_000).contains(&time_us), "tête de lecture : {time_us}");
        assert!(
            engine
                .error
                .as_deref()
                .is_none_or(|error| !error.contains("séquenceur"))
        );
    }
}

fn seconds_arg(time_us: i64) -> String {
    format!("{:.6}", time_us.max(0) as f64 / 1_000_000.0)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, mpsc};

    use super::{
        AudioPlanCancellation, AudioWindow, NativePlaybackEngine, lower_video_for_quiz,
        preview_animation, review_audio_plan_signature, video_preview_animation,
    };
    use crate::editing_studio::{
        AnimationProperty, ClipVisualVariation, ClipVisualVariations,
        Composition, CompositionKeyframe, KeyframeInterpolation, QuizClip, TextAlignment, TextClip,
        VideoClip,
    };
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

}
