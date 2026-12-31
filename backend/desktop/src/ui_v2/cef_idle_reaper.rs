use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

pub const DEFAULT_CEF_IDLE_TIMEOUT_SECS: u64 = 180;
/// Seuil d'alerte douce RAM (2,0 Gio) exposé dans la télémétrie CEF idle (STAB-4).
pub const CEF_IDLE_SOFT_RAM_ALERT_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Pendant un export, un navigateur masqué rend sa mémoire à FFmpeg plus tôt.
const EXPORT_CEF_IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const MIN_CEF_IDLE_TIMEOUT_SECS: u64 = 15;
const MAX_CEF_IDLE_TIMEOUT_SECS: u64 = 3600;

pub fn resolve_idle_timeout_from_env() -> Option<Duration> {
    let Ok(raw) = std::env::var("TRACK_CONTENT_CEF_IDLE_TIMEOUT_SEC") else {
        return Some(Duration::from_secs(DEFAULT_CEF_IDLE_TIMEOUT_SECS));
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Some(Duration::from_secs(DEFAULT_CEF_IDLE_TIMEOUT_SECS));
    }
    match trimmed.parse::<u64>() {
        Ok(0) => None,
        Ok(secs) => Some(Duration::from_secs(
            secs.clamp(MIN_CEF_IDLE_TIMEOUT_SECS, MAX_CEF_IDLE_TIMEOUT_SECS),
        )),
        Err(_) => Some(Duration::from_secs(DEFAULT_CEF_IDLE_TIMEOUT_SECS)),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CefSurfaceLifecycle {
    Stopped,
    Active,
    IdleCountdown { remaining_secs: u64 },
    Sleeping,
}

impl CefSurfaceLifecycle {
    pub fn as_json(self) -> Value {
        match self {
            Self::Stopped => json!({ "state": "stopped" }),
            Self::Active => json!({ "state": "active" }),
            Self::IdleCountdown { remaining_secs } => json!({
                "state": "idle_countdown",
                "remainingSecs": remaining_secs,
            }),
            Self::Sleeping => json!({ "state": "sleeping" }),
        }
    }
}

#[derive(Debug, Clone)]
struct SurfaceEntry {
    lifecycle: CefSurfaceLifecycle,
    hidden_since: Option<Instant>,
    reaped_count: u64,
}

impl Default for SurfaceEntry {
    fn default() -> Self {
        Self {
            lifecycle: CefSurfaceLifecycle::Stopped,
            hidden_since: None,
            reaped_count: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CefIdleReaper {
    timeout: Option<Duration>,
    surfaces: BTreeMap<&'static str, SurfaceEntry>,
    total_reaped_count: u64,
    last_snapshot_emit: Option<Instant>,
    dirty: bool,
}

impl Default for CefIdleReaper {
    fn default() -> Self {
        Self::new(resolve_idle_timeout_from_env())
    }
}

impl CefIdleReaper {
    pub fn new(timeout: Option<Duration>) -> Self {
        Self {
            timeout,
            surfaces: BTreeMap::new(),
            total_reaped_count: 0,
            last_snapshot_emit: None,
            dirty: true,
        }
    }

    /// Délai propre à ce cycle. Un délai plus court déjà demandé est gardé, et la
    /// mise en veille désactivée par `TRACK_CONTENT_CEF_IDLE_TIMEOUT_SEC=0` le reste.
    pub fn timeout_during_export(
        &self,
        requested: Option<Duration>,
        exporting: bool,
    ) -> Option<Duration> {
        if !exporting || self.timeout.is_none() {
            return requested;
        }
        Some(requested.map_or(EXPORT_CEF_IDLE_TIMEOUT, |requested| {
            requested.min(EXPORT_CEF_IDLE_TIMEOUT)
        }))
    }

    #[cfg(test)]
    pub fn reaped_count(&self) -> u64 {
        self.total_reaped_count
    }

    #[cfg(test)]
    pub fn lifecycle(&self, surface: &str) -> CefSurfaceLifecycle {
        self.surfaces
            .get(surface)
            .map(|entry| entry.lifecycle)
            .unwrap_or(CefSurfaceLifecycle::Stopped)
    }

    #[cfg(test)]
    pub fn evaluate_surface(
        &mut self,
        surface: &'static str,
        now: Instant,
        running: bool,
        visible: bool,
        busy: bool,
    ) -> bool {
        self.evaluate_surface_with_timeout(surface, now, running, visible, busy, None)
    }

    pub fn evaluate_surface_with_timeout(
        &mut self,
        surface: &'static str,
        now: Instant,
        running: bool,
        visible: bool,
        busy: bool,
        timeout_override: Option<Duration>,
    ) -> bool {
        let entry = self.surfaces.entry(surface).or_default();
        let prev_lifecycle = entry.lifecycle;

        if !running {
            entry.hidden_since = None;
            if entry.lifecycle != CefSurfaceLifecycle::Sleeping {
                entry.lifecycle = CefSurfaceLifecycle::Stopped;
            }
            if entry.lifecycle != prev_lifecycle {
                self.dirty = true;
            }
            return false;
        }

        if visible || busy {
            entry.hidden_since = None;
            entry.lifecycle = CefSurfaceLifecycle::Active;
            if entry.lifecycle != prev_lifecycle {
                self.dirty = true;
            }
            return false;
        }

        let Some(timeout) = timeout_override.or(self.timeout) else {
            entry.hidden_since = None;
            entry.lifecycle = CefSurfaceLifecycle::Active;
            if entry.lifecycle != prev_lifecycle {
                self.dirty = true;
            }
            return false;
        };

        let hidden_since = *entry.hidden_since.get_or_insert(now);
        let elapsed = now.saturating_duration_since(hidden_since);
        if elapsed >= timeout {
            entry.hidden_since = None;
            entry.lifecycle = CefSurfaceLifecycle::Sleeping;
            entry.reaped_count += 1;
            self.total_reaped_count += 1;
            self.dirty = true;
            return true;
        }

        let remaining_secs = timeout.saturating_sub(elapsed).as_secs().max(1);
        entry.lifecycle = CefSurfaceLifecycle::IdleCountdown { remaining_secs };
        if entry.lifecycle != prev_lifecycle {
            self.dirty = true;
        }
        false
    }

    pub fn take_snapshot_if_due(&mut self, now: Instant) -> Option<Value> {
        let due_by_time = self
            .last_snapshot_emit
            .is_none_or(|last| now.saturating_duration_since(last) >= Duration::from_secs(5));
        if !self.dirty && !due_by_time {
            return None;
        }
        self.dirty = false;
        self.last_snapshot_emit = Some(now);
        Some(self.snapshot_json())
    }

    pub fn snapshot_json(&self) -> Value {
        let mut surfaces_map = serde_json::Map::new();
        for (name, entry) in &self.surfaces {
            let mut obj = entry.lifecycle.as_json();
            if let Some(map) = obj.as_object_mut() {
                map.insert("reapedCount".into(), json!(entry.reaped_count));
            }
            surfaces_map.insert((*name).to_owned(), obj);
        }
        json!({
            "timeoutSecs": self.timeout.map(|d| d.as_secs()),
            "totalReapedCount": self.total_reaped_count,
            "softRamAlertBytes": CEF_IDLE_SOFT_RAM_ALERT_BYTES,
            "surfaces": surfaces_map,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cef_idle_reaper_triggers_after_timeout_and_resets_when_visible_or_busy() {
        let mut reaper = CefIdleReaper::new(Some(Duration::from_secs(30)));
        let t0 = Instant::now();

        assert!(!reaper.evaluate_surface("sites", t0, true, false, false));
        assert_eq!(
            reaper.lifecycle("sites"),
            CefSurfaceLifecycle::IdleCountdown { remaining_secs: 30 }
        );

        // Becoming visible resets the countdown.
        assert!(!reaper.evaluate_surface("sites", t0 + Duration::from_secs(20), true, true, false));
        assert_eq!(reaper.lifecycle("sites"), CefSurfaceLifecycle::Active);

        // Becoming busy while hidden also resets the countdown.
        assert!(!reaper.evaluate_surface("sites", t0 + Duration::from_secs(25), true, false, false));
        assert!(!reaper.evaluate_surface("sites", t0 + Duration::from_secs(40), true, false, true));
        assert_eq!(reaper.lifecycle("sites"), CefSurfaceLifecycle::Active);

        // Hidden and idle for full 30s triggers reap.
        let t_idle = t0 + Duration::from_secs(41);
        assert!(!reaper.evaluate_surface("sites", t_idle, true, false, false));
        assert!(reaper.evaluate_surface(
            "sites",
            t_idle + Duration::from_secs(30),
            true,
            false,
            false
        ));
    }

    #[test]
    fn cef_idle_reaper_disabled_when_timeout_is_none() {
        let mut reaper = CefIdleReaper::new(None);
        let t0 = Instant::now();

        assert!(!reaper.evaluate_surface("canvas_renderer", t0, true, false, false));
        assert!(!reaper.evaluate_surface(
            "canvas_renderer",
            t0 + Duration::from_secs(3600),
            true,
            false,
            false
        ));
        assert_eq!(reaper.reaped_count(), 0);
        assert_eq!(
            reaper.lifecycle("canvas_renderer"),
            CefSurfaceLifecycle::Active
        );
    }

    #[test]
    fn cef_idle_reaper_transitions_to_sleeping_and_increments_reaped_count() {
        let mut reaper = CefIdleReaper::new(Some(Duration::from_secs(15)));
        let t0 = Instant::now();

        assert!(!reaper.evaluate_surface("canvas_renderer", t0, true, false, false));
        assert!(reaper.evaluate_surface(
            "canvas_renderer",
            t0 + Duration::from_secs(15),
            true,
            false,
            false
        ));
        assert_eq!(
            reaper.lifecycle("canvas_renderer"),
            CefSurfaceLifecycle::Sleeping
        );
        assert_eq!(reaper.reaped_count(), 1);

        // Remains Sleeping while not running.
        assert!(!reaper.evaluate_surface(
            "canvas_renderer",
            t0 + Duration::from_secs(20),
            false,
            false,
            false
        ));
        assert_eq!(
            reaper.lifecycle("canvas_renderer"),
            CefSurfaceLifecycle::Sleeping
        );
    }

    #[test]
    fn an_export_shortens_the_idle_delay_without_enabling_a_disabled_reaper() {
        let secs = Duration::from_secs;
        let reaper = CefIdleReaper::new(Some(secs(180)));
        assert_eq!(reaper.timeout_during_export(None, false), None);
        assert_eq!(reaper.timeout_during_export(None, true), Some(secs(30)));
        assert_eq!(
            reaper.timeout_during_export(Some(secs(300)), true),
            Some(secs(30))
        );
        assert_eq!(
            reaper.timeout_during_export(Some(secs(15)), true),
            Some(secs(15))
        );
        let disabled = CefIdleReaper::new(None);
        assert_eq!(disabled.timeout_during_export(None, true), None);
    }

    #[test]
    fn controlled_idle_timeout_override_reaps_after_fifteen_seconds() {
        let mut reaper = CefIdleReaper::new(Some(Duration::from_secs(180)));
        let now = Instant::now();
        let timeout = Some(Duration::from_secs(15));
        assert!(!reaper.evaluate_surface_with_timeout(
            "sites",
            now,
            true,
            false,
            false,
            timeout,
        ));
        assert!(!reaper.evaluate_surface_with_timeout(
            "sites",
            now + Duration::from_secs(14),
            true,
            false,
            false,
            timeout,
        ));
        assert!(reaper.evaluate_surface_with_timeout(
            "sites",
            now + Duration::from_secs(15),
            true,
            false,
            false,
            timeout,
        ));
    }

    #[test]
    fn snapshot_exposes_two_gib_soft_ram_alert_threshold() {
        let reaper = CefIdleReaper::default();
        let snap = reaper.snapshot_json();
        assert_eq!(
            snap["softRamAlertBytes"],
            json!(CEF_IDLE_SOFT_RAM_ALERT_BYTES)
        );
    }
}
