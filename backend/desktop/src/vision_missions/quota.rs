//! Garde-fou 0 € (`BILLING_REQUIRED_BLOCKED`) et gestionnaire de quota/429
//! pour `gemini_api_free`, avec remise à zéro à minuit heure du Pacifique (UTC-8).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const DEFAULT_VISION_VIDEO_MODEL: &str = "gemini-3.8-flash";
pub const ALLOWED_FREE_VISION_MODELS: [&str; 3] = [
    "gemini-3.8-flash",
    "gemini-2.5-flash",
    "gemini-2.5-flash-lite",
];

const PACIFIC_OFFSET_SEC: i64 = -8 * 3_600;
const DAY_SEC: i64 = 86_400;
const DEFAULT_429_COOLDOWN_SEC: i64 = 90;

pub fn assert_free_vision_model(model: &str) -> Result<(), String> {
    if ALLOWED_FREE_VISION_MODELS.contains(&model.trim()) {
        Ok(())
    } else {
        Err(format!(
            "BILLING_REQUIRED_BLOCKED: Modèle Vision '{model}' non autorisé en mode 0 € gratuit."
        ))
    }
}

/// Calcule l'identifiant du jour Pacifique (`UTC-8`) et le prochain minuit Pacifique (epoch sec).
pub fn pacific_day_bounds(now_sec: i64) -> (i64, i64) {
    let pacific_sec = now_sec + PACIFIC_OFFSET_SEC;
    let day_index = pacific_sec.div_euclid(DAY_SEC);
    let next_midnight_pacific = (day_index + 1) * DAY_SEC;
    let next_midnight_utc = next_midnight_pacific - PACIFIC_OFFSET_SEC;
    (day_index, next_midnight_utc)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VisionQuotaState {
    pub pacific_day_index: i64,
    pub calls_today: u32,
    pub youtube_seconds_today: u64,
    pub cooldown_until_sec: Option<i64>,
    pub daily_exhausted: bool,
    pub last_status_code: Option<u16>,
    pub last_reason: String,
}

impl VisionQuotaState {
    pub fn load_default() -> Self {
        let Ok(path) = default_quota_path() else {
            return Self::default();
        };
        Self::load_from(&path)
    }

    pub fn load_from(path: &Path) -> Self {
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save_default(&self) {
        if let Ok(path) = default_quota_path() {
            let _ = self.save_to(&path);
        }
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, json.as_bytes()).map_err(|e| e.to_string())
    }

    pub fn roll_if_new_pacific_day(&mut self, now_sec: i64) {
        let (day_idx, _) = pacific_day_bounds(now_sec);
        if self.pacific_day_index != day_idx {
            self.pacific_day_index = day_idx;
            self.calls_today = 0;
            self.youtube_seconds_today = 0;
            self.cooldown_until_sec = None;
            self.daily_exhausted = false;
            self.last_status_code = None;
            self.last_reason.clear();
        }
    }

    pub fn can_call_api(&mut self, now_sec: i64) -> Result<(), String> {
        self.roll_if_new_pacific_day(now_sec);
        if self.daily_exhausted {
            let (_, reset_utc) = pacific_day_bounds(now_sec);
            let wait_min = ((reset_utc - now_sec).max(60)) / 60;
            return Err(format!(
                "Quota journalier Gemini API gratuit atteint (reprise à minuit Pacifique, ~{wait_min} min)."
            ));
        }
        if let Some(until) = self.cooldown_until_sec
            && now_sec < until
        {
            return Err(format!(
                "Pause anti-429 Gemini API active ({} s restantes).",
                until - now_sec
            ));
        }
        Ok(())
    }

    pub fn record_success(&mut self, now_sec: i64, youtube_duration_sec: u64) {
        self.roll_if_new_pacific_day(now_sec);
        self.calls_today = self.calls_today.saturating_add(1);
        self.youtube_seconds_today = self
            .youtube_seconds_today
            .saturating_add(youtube_duration_sec);
        self.cooldown_until_sec = None;
        self.last_status_code = Some(200);
        self.last_reason.clear();
    }

    pub fn record_http_error(
        &mut self,
        now_sec: i64,
        http_status: u16,
        retry_after_sec: Option<i64>,
        body_excerpt: &str,
    ) {
        self.roll_if_new_pacific_day(now_sec);
        self.last_status_code = Some(http_status);
        let lower = body_excerpt.to_ascii_lowercase();
        // `RESOURCE_EXHAUSTED` + `quota` accompagne aussi la simple limite par minute : seul un
        // marqueur journalier explicite bloque jusqu'à minuit.
        let is_daily = ["perday", "per_day", "per day", "requestsperday", "daily"]
            .iter()
            .any(|marker| lower.contains(marker));
        if http_status == 429 {
            if is_daily {
                let (_, reset_utc) = pacific_day_bounds(now_sec);
                self.daily_exhausted = true;
                self.cooldown_until_sec = Some(reset_utc);
                self.last_reason = "Quota journalier Gemini gratuit atteint (HTTP 429).".to_owned();
            } else {
                let wait = retry_after_sec.unwrap_or(DEFAULT_429_COOLDOWN_SEC).clamp(15, 3_600);
                self.cooldown_until_sec = Some(now_sec + wait);
                self.last_reason = format!("Limite de cadence Gemini API (HTTP 429 · pause {wait} s).");
            }
        } else {
            self.last_reason = format!("Erreur Gemini API HTTP {http_status}.");
        }
    }
}

fn default_quota_path() -> Result<PathBuf, String> {
    Ok(crate::desktop_data::root()?.join("vision-quota-state.json"))
}
