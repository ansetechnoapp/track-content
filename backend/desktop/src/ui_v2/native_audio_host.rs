//! Hôte thread-safe du moteur audio et de mesure natif (`NativePlaybackEngine`) pour UI v2.

use crate::editing_studio::{AudioMeterReadout, Composition, NativePlaybackEngine, StudioStore};
use crate::host_window::HostWakeup;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub(crate) type SharedNativeAudioHost = Arc<Mutex<NativeAudioHost>>;

#[derive(Default)]
pub(crate) struct NativeAudioHost {
    engine: NativePlaybackEngine,
    active_project_id: String,
    active_composition_id: Option<String>,
    playing: bool,
    playhead_us: i64,
    seek_generation: u64,
    cached_composition: Option<(String, u64, Composition)>,
    ffmpeg_path: Option<PathBuf>,
    ffmpeg_checked: bool,
}

pub(crate) fn new_shared_native_audio_host() -> SharedNativeAudioHost {
    Arc::new(Mutex::new(NativeAudioHost::default()))
}

impl NativeAudioHost {
    pub(crate) fn set_monitor(
        &mut self,
        mono: Option<bool>,
        dim: Option<bool>,
        listen_level: Option<f32>,
        listen_muted: Option<bool>,
    ) -> Value {
        if let Some(mono) = mono {
            self.engine.set_monitor_mono(mono);
        }
        if let Some(dim) = dim {
            self.engine.set_monitor_dim(dim);
        }
        if let Some(level) = listen_level {
            self.engine.set_master_volume(level.clamp(0.0, 2.0));
        }
        if let Some(muted) = listen_muted {
            self.engine.set_master_muted(muted);
        }
        self.monitor_snapshot()
    }

    pub(crate) fn monitor_snapshot(&self) -> Value {
        let meter_available = matches!(
            self.engine.meter_readout(),
            AudioMeterReadout::Measured { .. }
        );
        json!({
            "mono": self.engine.monitor_mono_enabled(),
            "dim": self.engine.monitor_dim_enabled(),
            "listenLevel": self.engine.master_volume(),
            "listenMuted": self.engine.master_muted(),
            "meterAvailable": meter_available,
        })
    }

    pub(crate) fn meter_snapshot(&self) -> Value {
        let monitor = self.monitor_snapshot();
        match self.engine.meter_readout() {
            AudioMeterReadout::Measured(m) => json!({
                "available": true,
                "source": "native-cpal",
                "momentaryLufs": m.momentary_lufs,
                "shortTermLufs": m.short_term_lufs,
                "integratedLufs": m.integrated_lufs,
                "truePeakDbtp": m.true_peak_dbtp,
                "clipping": m.true_peak_dbtp > -0.1,
                "monitor": monitor,
            }),
            AudioMeterReadout::Unavailable => json!({
                "available": false,
                "source": "preview-web-audio",
                "reason": "native_engine_idle",
                "notice": "Moteur audio natif en veille : les mesures basculent automatiquement sur Web Audio pendant l'aperçu navigateur.",
                "monitor": monitor,
            }),
        }
    }

    pub(crate) fn status_snapshot(&self) -> Value {
        let meter = self.meter_snapshot();
        json!({
            "available": meter.get("available").and_then(Value::as_bool).unwrap_or(false),
            "playing": self.playing,
            "playheadUs": self.playhead_us,
            "activeProjectId": if self.active_project_id.is_empty() { Value::Null } else { json!(self.active_project_id) },
            "activeCompositionId": self.active_composition_id,
            "monitor": meter.get("monitor").cloned().unwrap_or_else(|| self.monitor_snapshot()),
            "meter": meter,
        })
    }

    pub(crate) fn apply_transport(
        &mut self,
        project_id: &str,
        action: &str,
        composition_id: Option<&str>,
        playhead_us: Option<i64>,
    ) -> Result<Value, String> {
        if !project_id.trim().is_empty() && project_id != self.active_project_id {
            self.engine.clear_active_media();
            self.active_project_id = project_id.to_owned();
            self.cached_composition = None;
        }
        if let Some(comp_id) = composition_id.map(str::trim).filter(|s| !s.is_empty()) {
            self.active_composition_id = Some(comp_id.to_owned());
        }
        match action.trim() {
            "play" => {
                if let Some(pos) = playhead_us {
                    self.playhead_us = pos.max(0);
                    self.engine.set_position(self.playhead_us, true);
                    self.seek_generation = self.seek_generation.saturating_add(1);
                }
                self.playing = true;
            }
            "pause" => {
                self.playing = false;
                self.playhead_us = self.engine.current_time_us().max(0);
                self.engine.pause_at_current_time();
            }
            "seek" => {
                let pos = playhead_us.unwrap_or(self.playhead_us).max(0);
                self.playhead_us = pos;
                self.seek_generation = self.seek_generation.saturating_add(1);
                self.engine.set_position(pos, self.playing);
            }
            "stop" | "clear" => {
                self.playing = false;
                self.playhead_us = 0;
                self.seek_generation = self.seek_generation.saturating_add(1);
                self.engine.clear_active_media();
                if action.trim() == "clear" {
                    self.active_composition_id = None;
                    self.cached_composition = None;
                }
            }
            other => {
                return Err(format!("Action transport audio natif inconnue : {other}"));
            }
        }
        Ok(self.status_snapshot())
    }

    pub(crate) fn invalidate_composition(&mut self, composition_id: &str) {
        if composition_id.trim().is_empty()
            || self
                .cached_composition
                .as_ref()
                .is_some_and(|(id, _, _)| id == composition_id)
        {
            self.cached_composition = None;
        }
    }

    pub(crate) fn tick(&mut self, wakeup: &HostWakeup, active_project_id: &str) -> bool {
        if active_project_id != self.active_project_id {
            self.engine.clear_active_media();
            self.active_project_id = active_project_id.to_owned();
            self.active_composition_id = None;
            self.playing = false;
            self.playhead_us = 0;
            self.cached_composition = None;
            return false;
        }
        if !self.playing {
            return false;
        }
        let Some(comp_id) = self.active_composition_id.clone() else {
            return self.playing;
        };
        let composition = self.load_cached_composition(&comp_id);
        let Some(composition) = composition else {
            return self.playing;
        };
        if !self.ffmpeg_checked {
            self.ffmpeg_checked = true;
            self.ffmpeg_path = resolve_ffmpeg_path();
        }
        let (next_time_us, _) = self.engine.sync_composition(
            wakeup,
            self.ffmpeg_path.as_deref(),
            &composition,
            0,
            self.playhead_us,
            true,
            None,
            self.seek_generation,
        );
        self.playhead_us = next_time_us.max(0);
        self.playing
    }

    fn load_cached_composition(&mut self, composition_id: &str) -> Option<Composition> {
        if let Some((cached_id, _, comp)) = &self.cached_composition
            && cached_id == composition_id
        {
            return Some(comp.clone());
        }
        let store = StudioStore::open().ok()?;
        let comp = store
            .list_compositions(&self.active_project_id)
            .ok()?
            .into_iter()
            .find(|c| c.composition_id == composition_id)?;
        let rev = comp.revision;
        self.cached_composition = Some((composition_id.to_owned(), rev, comp.clone()));
        Some(comp)
    }
}

fn resolve_ffmpeg_path() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for candidate in [
            dir.join("runtime").join("ffmpeg.exe"),
            dir.join("ffmpeg.exe"),
            dir.join("runtime").join("ffmpeg"),
            dir.join("ffmpeg"),
        ] {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for bin in ["ffmpeg.exe", "ffmpeg"] {
                let candidate = dir.join(bin);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::NativeAudioHost;

    #[test]
    fn native_audio_host_updates_monitor_and_reports_honest_meter_when_idle() {
        let mut host = NativeAudioHost::default();
        let monitor = host.set_monitor(Some(true), Some(true), Some(0.65), Some(true));
        assert_eq!(monitor["mono"], true);
        assert_eq!(monitor["dim"], true);
        assert_eq!(monitor["listenMuted"], true);
        let level = monitor["listenLevel"].as_f64().unwrap();
        assert!((level - 0.65).abs() < 1e-5);

        let meter = host.meter_snapshot();
        assert_eq!(meter["available"], false);
        assert_eq!(meter["source"], "preview-web-audio");
        assert_eq!(meter["reason"], "native_engine_idle");
        assert!(meter.get("momentaryLufs").is_none());
    }
}
