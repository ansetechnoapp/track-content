use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use super::super::{AudioClipKind, GainPoint};
use super::clock::AudioMasterClock;

pub(crate) const PLAYBACK_SAMPLE_RATE: u32 = 48_000;
pub(crate) const AUDIO_WINDOW_BEHIND_US: i64 = 5_000_000;
pub(crate) const AUDIO_WINDOW_AHEAD_US: i64 = 30_000_000;
pub(crate) const AUDIO_SEGMENT_DURATION_US: i64 = 10_000_000;
pub(crate) const MAX_AUDIO_CACHE_BYTES: usize = 64 * 1024 * 1024;
pub(crate) const MAX_AUDIO_PLAN_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Debug)]
pub(crate) struct AudioSampleSegment {
    pub(crate) asset_sha256: String,
    pub(crate) chunk_index: u64,
    pub(crate) source_start_us: i64,
    pub(crate) samples: Arc<[f32]>,
}

pub(crate) struct AudioPlanMemoryBudget {
    segments: HashSet<(String, u64)>,
    bytes: usize,
    max_bytes: usize,
}

impl AudioPlanMemoryBudget {
    #[cfg(test)]
    fn with_capacity(max_bytes: usize) -> Self {
        Self {
            max_bytes,
            ..Self::default()
        }
    }

    pub(crate) fn account(&mut self, segments: &[AudioSampleSegment]) -> Result<(), String> {
        for segment in segments {
            let key = (segment.asset_sha256.clone(), segment.chunk_index);
            if self.segments.contains(&key) {
                continue;
            }
            let bytes = segment
                .samples
                .len()
                .saturating_mul(std::mem::size_of::<f32>());
            if self.bytes.saturating_add(bytes) > self.max_bytes {
                return Err(format!(
                    "La fenêtre audio dépasse la limite mémoire de {} Mio; réduis le nombre de sources audio simultanées.",
                    self.max_bytes / (1024 * 1024)
                ));
            }
            self.segments.insert(key);
            self.bytes = self.bytes.saturating_add(bytes);
        }
        Ok(())
    }

    #[cfg(test)]
    fn cached_bytes(&self) -> usize {
        self.bytes
    }
}

impl Default for AudioPlanMemoryBudget {
    fn default() -> Self {
        Self {
            segments: HashSet::new(),
            bytes: 0,
            max_bytes: MAX_AUDIO_PLAN_BYTES,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct AudioWindow {
    pub(crate) start_us: i64,
    pub(crate) end_us: i64,
}

impl AudioWindow {
    pub(crate) fn around(playhead_us: i64) -> Self {
        let playhead_us = playhead_us.max(0);
        Self {
            start_us: playhead_us.saturating_sub(AUDIO_WINDOW_BEHIND_US).max(0),
            end_us: playhead_us.saturating_add(AUDIO_WINDOW_AHEAD_US),
        }
    }

    pub(crate) fn contains(self, time_us: i64) -> bool {
        time_us >= self.start_us && time_us < self.end_us
    }

    pub(crate) fn needs_prefetch(self, time_us: i64) -> bool {
        time_us < self.start_us || time_us >= self.end_us.saturating_sub(AUDIO_WINDOW_BEHIND_US)
    }
}

pub(crate) struct AudioSegmentCache {
    entries: HashMap<(String, u64), AudioSegmentCacheEntry>,
    bytes: usize,
    tick: u64,
    max_bytes: usize,
}

struct AudioSegmentCacheEntry {
    samples: Arc<[f32]>,
    last_used: u64,
    bytes: usize,
}

impl AudioSegmentCache {
    #[cfg(test)]
    fn with_capacity(max_bytes: usize) -> Self {
        Self {
            max_bytes,
            ..Self::default()
        }
    }

    pub(crate) fn get(&mut self, sha256: &str, chunk_index: u64) -> Option<Arc<[f32]>> {
        let key = (sha256.to_owned(), chunk_index);
        self.tick = self.tick.wrapping_add(1);
        let entry = self.entries.get_mut(&key)?;
        entry.last_used = self.tick;
        Some(entry.samples.clone())
    }

    pub(crate) fn insert(
        &mut self,
        sha256: &str,
        chunk_index: u64,
        samples: Arc<[f32]>,
    ) -> Arc<[f32]> {
        if samples.is_empty() {
            return samples;
        }
        let key = (sha256.to_owned(), chunk_index);
        self.tick = self.tick.wrapping_add(1);
        if let Some(entry) = self.entries.get_mut(&key) {
            entry.last_used = self.tick;
            return entry.samples.clone();
        }

        let bytes = samples.len().saturating_mul(std::mem::size_of::<f32>());
        while self.bytes.saturating_add(bytes) > self.max_bytes {
            let Some(oldest_key) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            if let Some(oldest) = self.entries.remove(&oldest_key) {
                self.bytes = self.bytes.saturating_sub(oldest.bytes);
            }
        }

        if bytes <= self.max_bytes {
            self.bytes = self.bytes.saturating_add(bytes);
            self.entries.insert(
                key,
                AudioSegmentCacheEntry {
                    samples: samples.clone(),
                    last_used: self.tick,
                    bytes,
                },
            );
        }
        samples
    }

    pub(crate) fn retain_only(&mut self, used: &std::collections::HashSet<(String, u64)>) {
        let stale_keys = self
            .entries
            .keys()
            .filter(|key| !used.contains(*key))
            .cloned()
            .collect::<Vec<_>>();
        for key in stale_keys {
            if let Some(entry) = self.entries.remove(&key) {
                self.bytes = self.bytes.saturating_sub(entry.bytes);
            }
        }
    }

    #[cfg(test)]
    fn cached_bytes(&self) -> usize {
        self.bytes
    }
}

impl Default for AudioSegmentCache {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            bytes: 0,
            tick: 0,
            max_bytes: MAX_AUDIO_CACHE_BYTES,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct AudioMixPlan {
    pub(crate) clips: Vec<AudioClipMix>,
    pub(crate) window: AudioWindow,
}

#[derive(Clone, Debug)]
pub(crate) struct AudioClipMix {
    pub(crate) clip_id: String,
    pub(crate) kind: AudioClipKind,
    pub(crate) start_us: i64,
    pub(crate) source_in_us: i64,
    pub(crate) duration_us: i64,
    pub(crate) source_rate: f64,
    pub(crate) gain: f32,
    pub(crate) fade_in_us: i64,
    pub(crate) fade_out_us: i64,
    pub(crate) muted: bool,
    pub(crate) samples: Vec<AudioSampleSegment>,
    pub(crate) envelope: Vec<GainPoint>,
    pub(crate) ducking: Option<AudioDuckingMix>,
}

#[derive(Clone, Debug)]
pub(crate) struct AudioDuckingMix {
    pub(crate) voice_clip_ids: Vec<String>,
    pub(crate) target_gain: f32,
    pub(crate) attack_us: i64,
    pub(crate) release_us: i64,
}

impl AudioMixPlan {
    pub(crate) fn sample_at_us(&self, time_us: i64) -> (f32, f32) {
        if !self.window.contains(time_us) {
            return (0.0, 0.0);
        }
        let voiceover_active = self.clips.iter().any(|clip| {
            !clip.muted
                && clip.kind == AudioClipKind::Voiceover
                && time_us >= clip.start_us
                && time_us < clip.start_us.saturating_add(clip.duration_us)
        });
        let mut left = 0.0f32;
        let mut right = 0.0f32;
        for clip in self.clips.iter().filter(|clip| {
            !clip.muted
                && time_us >= clip.start_us
                && time_us < clip.start_us.saturating_add(clip.duration_us)
        }) {
            let local_us = time_us.saturating_sub(clip.start_us);
            let source_offset_us = (local_us as f64
                * if clip.source_rate.is_finite() {
                    clip.source_rate.clamp(0.1, 8.0)
                } else {
                    1.0
                }) as i64;
            let source_us = clip.source_in_us.saturating_add(source_offset_us);
            let source_chunk_index = (source_us.max(0) / AUDIO_SEGMENT_DURATION_US) as u64;
            let Some(segment) = clip.samples.iter().find(|segment| {
                segment.chunk_index == source_chunk_index && source_us >= segment.source_start_us
            }) else {
                continue;
            };
            let frame = (source_us.saturating_sub(segment.source_start_us).max(0) as u128)
                .saturating_mul(PLAYBACK_SAMPLE_RATE as u128)
                / 1_000_000;
            let sample_index = frame.saturating_mul(2).min(usize::MAX as u128) as usize;
            let Some(sample_pair) = segment
                .samples
                .get(sample_index..sample_index.saturating_add(2))
            else {
                continue;
            };

            let mut gain = clip.gain * envelope_gain(&clip.envelope, time_us);
            if clip.fade_in_us > 0 {
                gain *= (local_us as f32 / clip.fade_in_us as f32).clamp(0.0, 1.0);
            }
            if clip.fade_out_us > 0 {
                let remaining_us = clip
                    .start_us
                    .saturating_add(clip.duration_us)
                    .saturating_sub(time_us);
                gain *= (remaining_us as f32 / clip.fade_out_us as f32).clamp(0.0, 1.0);
            }
            if let Some(ducking) = &clip.ducking {
                gain *= duck_gain(ducking, &self.clips, time_us);
            } else if clip.kind == AudioClipKind::Music && voiceover_active {
                gain *= 0.35;
            }
            left += sample_pair[0] * gain;
            right += sample_pair[1] * gain;
        }
        (left.clamp(-1.0, 1.0), right.clamp(-1.0, 1.0))
    }
}

fn envelope_gain(points: &[GainPoint], timeline_us: i64) -> f32 {
    if points.is_empty() {
        return 1.0;
    }
    let mut before = None;
    let mut after = None;
    for point in points {
        if point.time_us <= timeline_us {
            if before.is_none_or(|current: &GainPoint| point.time_us > current.time_us) {
                before = Some(point);
            }
        } else if after.is_none_or(|current: &GainPoint| point.time_us < current.time_us) {
            after = Some(point);
        }
    }
    match (before, after) {
        (None, Some(after)) => after.gain,
        (Some(before), None) => before.gain,
        (Some(before), Some(after)) => {
            let span = after.time_us.saturating_sub(before.time_us).max(1) as f32;
            let mix = (timeline_us.saturating_sub(before.time_us) as f32 / span).clamp(0.0, 1.0);
            before.gain + (after.gain - before.gain) * mix
        }
        (None, None) => 1.0,
    }
}

fn duck_gain(settings: &AudioDuckingMix, clips: &[AudioClipMix], time_us: i64) -> f32 {
    let target = settings.target_gain.clamp(0.0, 1.0);
    let mut gain = 1.0f32;
    for voice in clips.iter().filter(|voice| {
        voice.kind == AudioClipKind::Voiceover
            && (settings.voice_clip_ids.is_empty()
                || settings
                    .voice_clip_ids
                    .iter()
                    .any(|id| id == &voice.clip_id))
    }) {
        let voice_start = voice.start_us;
        let voice_end = voice.start_us.saturating_add(voice.duration_us);
        let attack_start = voice_start.saturating_sub(settings.attack_us.max(0));
        let release_end = voice_end.saturating_add(settings.release_us.max(0));
        let value = if time_us >= voice_start && time_us < voice_end {
            target
        } else if settings.attack_us > 0 && time_us >= attack_start && time_us < voice_start {
            let progress = time_us.saturating_sub(attack_start) as f32 / settings.attack_us as f32;
            1.0 - (1.0 - target) * progress.clamp(0.0, 1.0)
        } else if settings.release_us > 0 && time_us >= voice_end && time_us < release_end {
            let progress = time_us.saturating_sub(voice_end) as f32 / settings.release_us as f32;
            target + (1.0 - target) * progress.clamp(0.0, 1.0)
        } else {
            1.0
        };
        gain = gain.min(value);
    }
    gain
}

#[cfg(windows)]
mod output {
    use std::{
        sync::{
            Arc, Mutex,
            atomic::{AtomicU32, Ordering},
            mpsc,
        },
        time::Duration,
    };

    use cpal::{
        SampleFormat, Stream, StreamConfig,
        traits::{DeviceTrait, HostTrait, StreamTrait},
    };

    use super::{AudioMasterClock, AudioMixPlan, PLAYBACK_SAMPLE_RATE};

    pub(crate) struct AudioOutput {
        stream: Stream,
        plan_tx: mpsc::Sender<Arc<AudioMixPlan>>,
        clock: AudioMasterClock,
        master_gain: Arc<AtomicU32>,
        stream_error: Arc<Mutex<Option<String>>>,
    }

    impl AudioOutput {
        pub(crate) fn new() -> Result<Self, String> {
            let host = cpal::default_host();
            let device = host.default_output_device().ok_or_else(|| {
                "Aucun périphérique de sortie audio WASAPI n’est disponible.".to_owned()
            })?;
            let supported = device
                .supported_output_configs()
                .map_err(|error| format!("Impossible d’inspecter la sortie audio : {error}"))?
                .find(|config| {
                    config.sample_format() == SampleFormat::F32
                        && config.channels() == 2
                        && config.min_sample_rate() <= PLAYBACK_SAMPLE_RATE
                        && config.max_sample_rate() >= PLAYBACK_SAMPLE_RATE
                })
                .map(|config| config.with_sample_rate(PLAYBACK_SAMPLE_RATE))
                .ok_or_else(|| {
                    "Le périphérique audio doit prendre en charge une sortie PCM float stéréo à 48 kHz."
                        .to_owned()
                })?;
            if supported.sample_format() != SampleFormat::F32 {
                return Err(format!(
                    "Le périphérique audio expose {:?}; le moteur demande une sortie PCM float.",
                    supported.sample_format()
                ));
            }
            let config: StreamConfig = supported.into();
            let sample_rate = config.sample_rate;
            let channels = config.channels.max(1) as usize;
            let clock = AudioMasterClock::new(sample_rate);
            let callback_clock = clock.clone();
            let master_gain = Arc::new(AtomicU32::new(1.0f32.to_bits()));
            let callback_master_gain = master_gain.clone();
            let stream_error = Arc::new(Mutex::new(None));
            let callback_error = stream_error.clone();
            let (plan_tx, plan_rx) = mpsc::channel::<Arc<AudioMixPlan>>();
            let mut plan = Arc::new(AudioMixPlan::default());
            let stream = device
                .build_output_stream(
                    config.clone(),
                    move |output: &mut [f32], info| {
                        while let Ok(next_plan) = plan_rx.try_recv() {
                            plan = next_plan;
                        }
                        let playback_ns =
                            info.timestamp().playback.as_nanos().min(u64::MAX as u128) as u64;
                        callback_clock.anchor_output_buffer(playback_ns);
                        output.fill(0.0);
                        if !callback_clock.is_playing() {
                            return;
                        }
                        let start_us = callback_clock.timeline_time_us_at(playback_ns);
                        let master_gain =
                            f32::from_bits(callback_master_gain.load(Ordering::Relaxed))
                                .clamp(0.0, 1.0);
                        for (frame_index, frame) in output.chunks_mut(channels).enumerate() {
                            let frame_offset_us = (frame_index as u128).saturating_mul(1_000_000)
                                / sample_rate.max(1) as u128;
                            let time_us = start_us
                                .saturating_add(frame_offset_us.min(i64::MAX as u128) as i64);
                            let (left, right) = plan.sample_at_us(time_us);
                            match frame {
                                [mono] => *mono = (left + right) * 0.5 * master_gain,
                                [left_out, right_out, rest @ ..] => {
                                    *left_out = left * master_gain;
                                    *right_out = right * master_gain;
                                    rest.fill(0.0);
                                }
                                [] => {}
                            }
                        }
                    },
                    move |error| {
                        if let Ok(mut latest) = callback_error.lock() {
                            *latest = Some(format!("Sortie audio Studio interrompue : {error}"));
                        }
                    },
                    Some(Duration::from_millis(50)),
                )
                .map_err(|error| format!("Impossible de créer la sortie audio native : {error}"))?;
            stream
                .play()
                .map_err(|error| format!("Impossible de démarrer l’horloge WASAPI : {error}"))?;
            Ok(Self {
                stream,
                plan_tx,
                clock,
                master_gain,
                stream_error,
            })
        }

        pub(crate) fn set_plan(&self, plan: Arc<AudioMixPlan>) {
            let _ = self.plan_tx.send(plan);
        }

        pub(crate) fn set_position(&self, time_us: i64, playing: bool) {
            let now = self.stream.now().as_nanos().min(u64::MAX as u128) as u64;
            self.clock.set_position(time_us, playing, now);
        }

        pub(crate) fn current_time_us(&self) -> i64 {
            let now = self.stream.now().as_nanos().min(u64::MAX as u128) as u64;
            self.clock.current_time_us_at(now)
        }

        pub(crate) fn set_master_gain(&self, gain: f32) {
            self.master_gain
                .store(gain.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        }

        pub(crate) fn take_error(&self) -> Option<String> {
            self.stream_error.lock().ok()?.take()
        }
    }

    impl Drop for AudioOutput {
        fn drop(&mut self) {
            use cpal::traits::StreamTrait;
            let _ = self.stream.pause();
        }
    }
}

#[cfg(not(windows))]
mod output {
    use std::sync::Arc;

    use super::AudioMixPlan;

    pub(crate) struct AudioOutput;

    impl AudioOutput {
        pub(crate) fn new() -> Result<Self, String> {
            Err("La sortie audio native WASAPI est disponible sur Windows.".to_owned())
        }
        pub(crate) fn set_plan(&self, _plan: Arc<AudioMixPlan>) {}
        pub(crate) fn set_position(&self, _time_us: i64, _playing: bool) {}
        pub(crate) fn set_master_gain(&self, _gain: f32) {}
        pub(crate) fn take_error(&self) -> Option<String> {
            None
        }
        pub(crate) fn current_time_us(&self) -> i64 {
            0
        }
    }
}

pub(crate) use output::AudioOutput;

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{
        AUDIO_SEGMENT_DURATION_US, AudioClipMix, AudioDuckingMix, AudioMixPlan,
        AudioPlanMemoryBudget, AudioSampleSegment, AudioSegmentCache, AudioWindow,
        PLAYBACK_SAMPLE_RATE,
    };
    use crate::editing_studio::{AudioClipKind, GainPoint};

    fn samples_for(seconds: f32) -> Vec<AudioSampleSegment> {
        let frames = (seconds * PLAYBACK_SAMPLE_RATE as f32) as usize;
        vec![AudioSampleSegment {
            asset_sha256: "test".into(),
            chunk_index: 0,
            source_start_us: 0,
            samples: (0..frames * 2).map(|_| 0.5).collect::<Vec<_>>().into(),
        }]
    }

    fn window() -> AudioWindow {
        AudioWindow {
            start_us: 0,
            end_us: i64::MAX,
        }
    }

    #[test]
    fn mixer_applies_clip_gain_envelope_and_fades_without_interrupting_time() {
        let plan = AudioMixPlan {
            clips: vec![AudioClipMix {
                clip_id: "voice".into(),
                kind: AudioClipKind::Voiceover,
                start_us: 0,
                source_in_us: 0,
                duration_us: 1_000_000,
                source_rate: 1.0,
                gain: 1.0,
                fade_in_us: 100_000,
                fade_out_us: 0,
                muted: false,
                samples: samples_for(1.0),
                envelope: vec![GainPoint {
                    time_us: 0,
                    gain: 0.5,
                }],
                ducking: None,
            }],
            window: window(),
        };

        assert_eq!(plan.sample_at_us(0), (0.0, 0.0));
        let (left, right) = plan.sample_at_us(50_000);
        assert!((left - 0.125).abs() < 0.0001);
        assert!((right - 0.125).abs() < 0.0001);
    }

    #[test]
    fn offset_clip_envelope_points_use_global_timeline_time() {
        let plan = AudioMixPlan {
            clips: vec![AudioClipMix {
                clip_id: "voice-offset".into(),
                kind: AudioClipKind::Voiceover,
                start_us: 2_000_000,
                source_in_us: 0,
                duration_us: 1_000_000,
                source_rate: 1.0,
                gain: 1.0,
                fade_in_us: 0,
                fade_out_us: 0,
                muted: false,
                samples: samples_for(1.0),
                envelope: vec![
                    GainPoint {
                        time_us: 2_000_000,
                        gain: 0.25,
                    },
                    GainPoint {
                        time_us: 2_500_000,
                        gain: 0.75,
                    },
                ],
                ducking: None,
            }],
            window: window(),
        };

        assert!((plan.sample_at_us(2_000_000).0 - 0.125).abs() < 0.0001);
        assert!((plan.sample_at_us(2_250_000).0 - 0.25).abs() < 0.0001);
        assert!((plan.sample_at_us(2_500_000).0 - 0.375).abs() < 0.0001);
    }

    #[test]
    fn music_ducks_during_voiceover_and_restores_after_release() {
        let music = AudioClipMix {
            clip_id: "music".into(),
            kind: AudioClipKind::Music,
            start_us: 0,
            source_in_us: 0,
            duration_us: 2_000_000,
            source_rate: 1.0,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            muted: false,
            samples: samples_for(2.0),
            envelope: Vec::new(),
            ducking: Some(AudioDuckingMix {
                voice_clip_ids: vec!["voice".into()],
                target_gain: 0.2,
                attack_us: 100_000,
                release_us: 200_000,
            }),
        };
        let voice = AudioClipMix {
            clip_id: "voice".into(),
            kind: AudioClipKind::Voiceover,
            start_us: 500_000,
            source_in_us: 0,
            duration_us: 500_000,
            source_rate: 1.0,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            muted: false,
            samples: samples_for(1.0),
            envelope: Vec::new(),
            ducking: None,
        };
        let plan = AudioMixPlan {
            clips: vec![music.clone(), voice],
            window: window(),
        };

        assert!((plan.sample_at_us(450_000).0 - 0.3).abs() < 0.0001);
        assert!((plan.sample_at_us(750_000).0 - 0.6).abs() < 0.0001);
        assert!((plan.sample_at_us(1_100_000).0 - 0.3).abs() < 0.0001);
    }

    #[test]
    fn sample_plan_switches_segments_at_the_source_chunk_boundary() {
        let segment = |chunk_index, source_start_us, sample| AudioSampleSegment {
            asset_sha256: "test".into(),
            chunk_index,
            source_start_us,
            samples: vec![sample, sample].into(),
        };
        let plan = AudioMixPlan {
            clips: vec![AudioClipMix {
                clip_id: "voice".into(),
                kind: AudioClipKind::Voiceover,
                start_us: 0,
                source_in_us: 0,
                duration_us: 20_000_000,
                source_rate: 1.0,
                gain: 1.0,
                fade_in_us: 0,
                fade_out_us: 0,
                muted: false,
                samples: vec![
                    segment(0, 0, 0.25),
                    segment(1, AUDIO_SEGMENT_DURATION_US, 0.75),
                ],
                envelope: Vec::new(),
                ducking: None,
            }],
            window: AudioWindow {
                start_us: 0,
                end_us: 20_000_000,
            },
        };

        assert_eq!(plan.sample_at_us(0), (0.25, 0.25));
        assert_eq!(plan.sample_at_us(AUDIO_SEGMENT_DURATION_US), (0.75, 0.75));
    }

    #[test]
    fn segment_cache_evicts_the_least_recently_used_key_at_its_budget() {
        let mut cache = AudioSegmentCache::with_capacity(32);
        let samples: Arc<[f32]> = vec![0.25; 4].into();
        cache.insert("asset", 0, samples.clone());
        cache.insert("asset", 1, samples.clone());
        assert!(cache.get("asset", 0).is_some());

        cache.insert("asset", 2, samples);

        assert!(cache.get("asset", 0).is_some());
        assert!(cache.get("asset", 1).is_none());
        assert!(cache.get("asset", 2).is_some());
        assert_eq!(cache.cached_bytes(), 32);
    }

    #[test]
    fn audio_plan_budget_counts_shared_chunks_once_and_rejects_overflow() {
        let segment = |asset_sha256: &str, chunk_index| AudioSampleSegment {
            asset_sha256: asset_sha256.to_owned(),
            chunk_index,
            source_start_us: 0,
            samples: vec![0.25; 4].into(),
        };
        let first = segment("asset-a", 0);
        let second = segment("asset-b", 0);
        let third = segment("asset-c", 0);
        let mut budget = AudioPlanMemoryBudget::with_capacity(32);

        budget.account(std::slice::from_ref(&first)).unwrap();
        budget.account(std::slice::from_ref(&first)).unwrap();
        assert_eq!(budget.cached_bytes(), 16);
        budget.account(std::slice::from_ref(&second)).unwrap();

        assert!(budget.account(std::slice::from_ref(&third)).is_err());
        assert_eq!(budget.cached_bytes(), 32);
    }

    #[test]
    fn audio_window_keeps_a_short_preroll_and_prefetches_before_the_end() {
        let initial = AudioWindow::around(0);
        assert_eq!(initial.start_us, 0);
        assert_eq!(initial.end_us, 30_000_000);
        assert!(!initial.needs_prefetch(24_999_999));
        assert!(initial.needs_prefetch(25_000_000));

        let later = AudioWindow::around(42_000_000);
        assert_eq!(later.start_us, 37_000_000);
        assert_eq!(later.end_us, 72_000_000);
    }
}
