use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering},
};

#[derive(Clone)]
pub(crate) struct AudioMasterClock {
    state: Arc<ClockState>,
}

struct ClockState {
    sequence: AtomicU64,
    generation: AtomicU64,
    anchored_generation: AtomicU64,
    anchor_stream_ns: AtomicU64,
    base_time_us: AtomicI64,
    is_playing: AtomicBool,
    samples_played: AtomicU64,
    sample_rate: u32,
}

#[derive(Clone, Copy)]
struct ClockSnapshot {
    generation: u64,
    anchored_generation: u64,
    anchor_stream_ns: u64,
    base_time_us: i64,
    is_playing: bool,
}

impl AudioMasterClock {
    pub(crate) fn new(sample_rate: u32) -> Self {
        Self {
            state: Arc::new(ClockState {
                sequence: AtomicU64::new(0),
                generation: AtomicU64::new(0),
                anchored_generation: AtomicU64::new(0),
                anchor_stream_ns: AtomicU64::new(0),
                base_time_us: AtomicI64::new(0),
                is_playing: AtomicBool::new(false),
                samples_played: AtomicU64::new(0),
                sample_rate: sample_rate.max(1),
            }),
        }
    }

    /// Rebase playback. When starting, the first output callback supplies the
    /// device's predicted DAC time, so the clock begins with its first sample.
    pub(crate) fn set_position(&self, time_us: i64, playing: bool, now_stream_ns: u64) {
        self.state.sequence.fetch_add(1, Ordering::AcqRel);
        let generation = self
            .state
            .generation
            .load(Ordering::Relaxed)
            .wrapping_add(1);
        self.state
            .base_time_us
            .store(time_us.max(0), Ordering::Relaxed);
        self.state.is_playing.store(playing, Ordering::Relaxed);
        if playing {
            self.state.generation.store(generation, Ordering::Relaxed);
        } else {
            self.state
                .anchor_stream_ns
                .store(now_stream_ns, Ordering::Relaxed);
            self.state.generation.store(generation, Ordering::Relaxed);
            self.state
                .anchored_generation
                .store(generation, Ordering::Relaxed);
        }
        self.state.samples_played.store(0, Ordering::Relaxed);
        self.state.sequence.fetch_add(1, Ordering::Release);
    }

    /// Called by the audio callback before filling each output buffer.
    pub(crate) fn anchor_output_buffer(&self, playback_stream_ns: u64) {
        let generation = self.state.generation.load(Ordering::Acquire);
        if self.state.anchored_generation.load(Ordering::Acquire) == generation {
            return;
        }
        let before = self.state.sequence.load(Ordering::Acquire);
        if before & 1 != 0 || self.state.generation.load(Ordering::Acquire) != generation {
            return;
        }
        self.state
            .anchor_stream_ns
            .store(playback_stream_ns, Ordering::Relaxed);
        if self.state.sequence.load(Ordering::Acquire) == before {
            self.state
                .anchored_generation
                .store(generation, Ordering::Release);
        }
    }

    pub(crate) fn current_time_us_at(&self, now_stream_ns: u64) -> i64 {
        let snapshot = self.snapshot();
        let time_us = self.time_for_snapshot(snapshot, now_stream_ns);
        if snapshot.is_playing && snapshot.generation == snapshot.anchored_generation {
            let elapsed_ns = now_stream_ns.saturating_sub(snapshot.anchor_stream_ns) as u128;
            let samples = elapsed_ns
                .saturating_mul(self.state.sample_rate as u128)
                .checked_div(1_000_000_000)
                .unwrap_or_default()
                .min(u64::MAX as u128) as u64;
            self.state.samples_played.store(samples, Ordering::Relaxed);
        } else {
            self.state.samples_played.store(0, Ordering::Relaxed);
        }
        time_us
    }

    pub(crate) fn timeline_time_us_at(&self, playback_stream_ns: u64) -> i64 {
        let snapshot = self.snapshot();
        self.time_for_snapshot(snapshot, playback_stream_ns)
    }

    #[cfg(test)]
    pub(crate) fn samples_played(&self) -> u64 {
        self.state.samples_played.load(Ordering::Relaxed)
    }

    pub(crate) fn is_playing(&self) -> bool {
        self.state.is_playing.load(Ordering::Acquire)
    }

    fn snapshot(&self) -> ClockSnapshot {
        loop {
            let before = self.state.sequence.load(Ordering::Acquire);
            if before & 1 != 0 {
                std::hint::spin_loop();
                continue;
            }
            let snapshot = ClockSnapshot {
                generation: self.state.generation.load(Ordering::Relaxed),
                anchored_generation: self.state.anchored_generation.load(Ordering::Acquire),
                anchor_stream_ns: self.state.anchor_stream_ns.load(Ordering::Relaxed),
                base_time_us: self.state.base_time_us.load(Ordering::Relaxed),
                is_playing: self.state.is_playing.load(Ordering::Relaxed),
            };
            if self.state.sequence.load(Ordering::Acquire) == before {
                return snapshot;
            }
        }
    }

    fn time_for_snapshot(&self, snapshot: ClockSnapshot, stream_ns: u64) -> i64 {
        if !snapshot.is_playing || snapshot.generation != snapshot.anchored_generation {
            return snapshot.base_time_us;
        }
        let elapsed_ns = stream_ns.saturating_sub(snapshot.anchor_stream_ns) as u128;
        let elapsed_samples = elapsed_ns
            .saturating_mul(self.state.sample_rate as u128)
            .checked_div(1_000_000_000)
            .unwrap_or_default();
        let elapsed_us = elapsed_samples
            .saturating_mul(1_000_000)
            .checked_div(self.state.sample_rate as u128)
            .unwrap_or_default()
            .min(i64::MAX as u128) as i64;
        snapshot.base_time_us.saturating_add(elapsed_us)
    }
}

#[cfg(test)]
mod tests {
    use super::AudioMasterClock;

    #[test]
    fn clock_is_stationary_until_first_device_output_buffer() {
        let clock = AudioMasterClock::new(48_000);
        clock.set_position(1_250_000, true, 1_000_000_000);

        assert_eq!(clock.current_time_us_at(1_500_000_000), 1_250_000);

        clock.anchor_output_buffer(1_600_000_000);
        assert_eq!(clock.current_time_us_at(1_700_000_000), 1_350_000);
        assert_eq!(clock.samples_played(), 4_800);
    }

    #[test]
    fn pause_and_seek_rebase_the_audio_clock() {
        let clock = AudioMasterClock::new(48_000);
        clock.set_position(0, true, 0);
        clock.anchor_output_buffer(1_000_000_000);
        let current = clock.current_time_us_at(1_250_000_000);
        assert_eq!(current, 250_000);

        clock.set_position(current, false, 1_250_000_000);
        assert_eq!(clock.current_time_us_at(2_000_000_000), 250_000);
        assert_eq!(clock.samples_played(), 0);

        clock.set_position(7_000_000, true, 2_000_000_000);
        assert_eq!(clock.current_time_us_at(2_100_000_000), 7_000_000);
        clock.anchor_output_buffer(2_100_000_000);
        assert_eq!(clock.current_time_us_at(2_600_000_000), 7_500_000);
    }
}
