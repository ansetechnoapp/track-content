use std::time::{Duration, Instant};

pub const DEFAULT_WEBVIEW_IDLE_LOW_MEM_SECS: u64 = 30;
const MIN_WEBVIEW_IDLE_SECS: u64 = 10;
const MAX_WEBVIEW_IDLE_SECS: u64 = 3600;

pub fn resolve_idle_timeout_from_env() -> Option<Duration> {
    let Ok(raw) = std::env::var("TRACK_CONTENT_WEBVIEW_IDLE_SUSPEND_SEC") else {
        return Some(Duration::from_secs(DEFAULT_WEBVIEW_IDLE_LOW_MEM_SECS));
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Some(Duration::from_secs(DEFAULT_WEBVIEW_IDLE_LOW_MEM_SECS));
    }
    match trimmed.parse::<u64>() {
        Ok(0) => None,
        Ok(secs) => Some(Duration::from_secs(
            secs.clamp(MIN_WEBVIEW_IDLE_SECS, MAX_WEBVIEW_IDLE_SECS),
        )),
        Err(_) => Some(Duration::from_secs(DEFAULT_WEBVIEW_IDLE_LOW_MEM_SECS)),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebViewMemoryAction {
    None,
    SetNormalAndResume,
    SetLowMemory,
    SetLowMemoryAndSuspend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GuardState {
    Normal,
    Low,
    Suspended,
}

#[derive(Debug, Clone)]
pub struct WebViewMemoryGuard {
    timeout: Option<Duration>,
    state: GuardState,
    idle_since: Option<Instant>,
}

impl Default for WebViewMemoryGuard {
    fn default() -> Self {
        Self::new(resolve_idle_timeout_from_env())
    }
}

impl WebViewMemoryGuard {
    pub fn new(timeout: Option<Duration>) -> Self {
        Self {
            timeout,
            state: GuardState::Normal,
            idle_since: None,
        }
    }

    pub fn evaluate(
        &mut self,
        now: Instant,
        focused: bool,
        exposed: bool,
        busy: bool,
    ) -> WebViewMemoryAction {
        if focused || busy {
            self.idle_since = None;
            if self.state != GuardState::Normal {
                self.state = GuardState::Normal;
                return WebViewMemoryAction::SetNormalAndResume;
            }
            return WebViewMemoryAction::None;
        }

        let Some(timeout) = self.timeout else {
            self.idle_since = None;
            return WebViewMemoryAction::None;
        };

        let idle_since = *self.idle_since.get_or_insert(now);
        if now.saturating_duration_since(idle_since) < timeout {
            return WebViewMemoryAction::None;
        }

        let target = if exposed {
            GuardState::Low
        } else {
            GuardState::Suspended
        };

        if self.state == target {
            return WebViewMemoryAction::None;
        }
        self.state = target;
        match target {
            GuardState::Low => WebViewMemoryAction::SetLowMemory,
            GuardState::Suspended => WebViewMemoryAction::SetLowMemoryAndSuspend,
            GuardState::Normal => WebViewMemoryAction::None,
        }
    }
}

/// Niveau COM effectif : `ICoreWebView2_19::SetMemoryUsageTargetLevel` via
/// `wry::WebViewExtWindows::set_memory_usage_level` ; la suspension utilise
/// `set_visible(false)` (TrySuspend/ICoreWebView2_3 non atteignable sans toucher Cargo.toml).
#[cfg(windows)]
pub fn apply_webview2_memory_action(webview: &wry::WebView, action: WebViewMemoryAction) {
    use wry::{MemoryUsageLevel, WebViewExtWindows};
    match action {
        WebViewMemoryAction::None => {}
        WebViewMemoryAction::SetNormalAndResume => {
            let _ = webview.set_visible(true);
            let _ = webview.set_memory_usage_level(MemoryUsageLevel::Normal);
        }
        WebViewMemoryAction::SetLowMemory => {
            let _ = webview.set_memory_usage_level(MemoryUsageLevel::Low);
        }
        WebViewMemoryAction::SetLowMemoryAndSuspend => {
            let _ = webview.set_memory_usage_level(MemoryUsageLevel::Low);
            let _ = webview.set_visible(false);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webview_guard_waits_for_idle_timeout_before_lowering_memory() {
        let mut guard = WebViewMemoryGuard::new(Some(Duration::from_secs(30)));
        let t0 = Instant::now();
        assert_eq!(guard.evaluate(t0, false, true, false), WebViewMemoryAction::None);
        assert_eq!(
            guard.evaluate(t0 + Duration::from_secs(29), false, true, false),
            WebViewMemoryAction::None
        );
        assert_eq!(
            guard.evaluate(t0 + Duration::from_secs(30), false, true, false),
            WebViewMemoryAction::SetLowMemory
        );
        // Ne ré-émet pas deux fois.
        assert_eq!(
            guard.evaluate(t0 + Duration::from_secs(35), false, true, false),
            WebViewMemoryAction::None
        );
    }

    #[test]
    fn webview_guard_suspends_when_minimized_and_resumes_on_focus() {
        let mut guard = WebViewMemoryGuard::new(Some(Duration::from_secs(15)));
        let t0 = Instant::now();
        assert_eq!(guard.evaluate(t0, false, false, false), WebViewMemoryAction::None);
        assert_eq!(
            guard.evaluate(t0 + Duration::from_secs(15), false, false, false),
            WebViewMemoryAction::SetLowMemoryAndSuspend
        );
        assert_eq!(
            guard.evaluate(t0 + Duration::from_secs(20), true, true, false),
            WebViewMemoryAction::SetNormalAndResume
        );
        assert_eq!(
            guard.evaluate(t0 + Duration::from_secs(21), true, true, false),
            WebViewMemoryAction::None
        );
    }

    #[test]
    fn webview_guard_blocks_suspend_while_audio_or_agent_is_busy() {
        let mut guard = WebViewMemoryGuard::new(Some(Duration::from_secs(10)));
        let t0 = Instant::now();
        assert_eq!(guard.evaluate(t0, false, false, true), WebViewMemoryAction::None);
        assert_eq!(
            guard.evaluate(t0 + Duration::from_secs(120), false, false, true),
            WebViewMemoryAction::None
        );
    }

    #[test]
    fn webview_guard_disabled_when_timeout_is_none() {
        let mut guard = WebViewMemoryGuard::new(None);
        let t0 = Instant::now();
        assert_eq!(guard.evaluate(t0, false, false, false), WebViewMemoryAction::None);
        assert_eq!(
            guard.evaluate(t0 + Duration::from_secs(3600), false, false, false),
            WebViewMemoryAction::None
        );
    }
}

