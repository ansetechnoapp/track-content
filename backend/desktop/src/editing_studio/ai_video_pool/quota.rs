//! Compteur local des quotas quotidiens Vidéo IA 0 € (reset 24 h glissant, 00h00 UTC = 01h00 WAT
//! et fenêtre de pause pointe Google Flow 14h00-17h00 UTC = 15h00-18h00 WAT).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::google_drive::scope::write_bytes_atomic;

use super::{
    AiVideoMode, AiVideoProviderSpec, AiVideoRegistry, AiVideoRole, CommercialStatus,
    load_builtin_registry,
};

const ROLLING_WINDOW_SEC: i64 = 86_400;

pub fn now_unix_sec() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .min(i64::MAX as u64) as i64
}

/// Retourne `(YYYY-MM-DD, utc_hour)` sans dépendance externe (algorithme civil_from_days).
pub fn utc_day_and_hour(unix_sec: i64) -> (String, u8) {
    let days = unix_sec.div_euclid(86_400);
    let sec_of_day = unix_sec.rem_euclid(86_400);
    let hour = (sec_of_day / 3_600) as u8;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    (format!("{year:04}-{m:02}-{d:02}"), hour)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
struct ProviderUsageState {
    utc_day: String,
    clips_today_utc: u32,
    rolling_timestamps: Vec<i64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
struct AiVideoUsageLedger {
    schema_version: u32,
    providers: BTreeMap<String, ProviderUsageState>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderQuotaStatus {
    pub id: String,
    pub lane: String,
    pub used: u32,
    pub limit: u32,
    pub remaining: u32,
    pub available_now: bool,
    pub blocked_reason: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PoolStatusReport {
    pub schema_version: u32,
    pub utc_day: String,
    pub wat_hour: u8,
    pub flow_peak_pause_active: bool,
    pub total_commercial_remaining_today: u32,
    pub providers: Vec<ProviderQuotaStatus>,
}

pub struct AiVideoQuotaStore {
    path: PathBuf,
    ledger: AiVideoUsageLedger,
}

impl AiVideoQuotaStore {
    pub fn default_path() -> Result<PathBuf, String> {
        Ok(crate::desktop_data::root()?
            .join("editing-studio")
            .join("ai-video-quotas.json"))
    }

    pub fn open_default() -> Result<Self, String> {
        Ok(Self::load_from(Self::default_path()?))
    }

    pub fn load_from(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let ledger = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<AiVideoUsageLedger>(&bytes).ok())
            .unwrap_or_else(|| AiVideoUsageLedger {
                schema_version: 1,
                providers: BTreeMap::new(),
            });
        Self { path, ledger }
    }

    fn save(&self) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(&self.ledger)
            .map_err(|err| format!("Sérialisation ai-video-quotas.json impossible : {err}"))?;
        write_bytes_atomic(&self.path, &bytes)
    }

    pub fn used_for(&self, spec: &AiVideoProviderSpec, now_sec: i64) -> u32 {
        let Some(entry) = self.ledger.providers.get(&spec.id) else {
            return 0;
        };
        if spec.reset_mode == "utc_midnight" {
            let (today, _) = utc_day_and_hour(now_sec);
            if entry.utc_day == today {
                entry.clips_today_utc
            } else {
                0
            }
        } else {
            let cutoff = now_sec.saturating_sub(ROLLING_WINDOW_SEC);
            entry
                .rolling_timestamps
                .iter()
                .filter(|&&ts| ts > cutoff)
                .count() as u32
        }
    }

    pub fn record_clip_usage(
        &mut self,
        registry: &AiVideoRegistry,
        provider_id: &str,
        model_id: Option<&str>,
        clips: u32,
        now_sec: i64,
    ) -> Result<ProviderQuotaStatus, String> {
        let spec = registry
            .providers
            .iter()
            .find(|p| p.id == provider_id)
            .ok_or_else(|| {
                format!(
                    "NON_COMMERCIAL_OR_UNKNOWN_PROVIDER: '{provider_id}' n'est pas dans la liste blanche."
                )
            })?;
        if let Some(model) = model_id
            && spec.is_model_denied(model)
        {
            return Err(format!(
                "DENIED_MODEL_BLOCKED: Modèle '{model}' interdit en monétisation sur '{}'.",
                spec.id
            ));
        }
        let (today, _) = utc_day_and_hour(now_sec);
        let cutoff = now_sec.saturating_sub(ROLLING_WINDOW_SEC);
        let entry = self.ledger.providers.entry(spec.id.clone()).or_default();
        if entry.utc_day != today {
            entry.utc_day = today;
            entry.clips_today_utc = 0;
        }
        entry.rolling_timestamps.retain(|&ts| ts > cutoff);
        let count = clips.clamp(1, 20);
        entry.clips_today_utc = entry.clips_today_utc.saturating_add(count);
        for _ in 0..count {
            entry.rolling_timestamps.push(now_sec);
        }
        self.ledger.schema_version = 1;
        self.save()?;
        Ok(self.status_for(spec, now_sec))
    }

    pub fn status_for(&self, spec: &AiVideoProviderSpec, now_sec: i64) -> ProviderQuotaStatus {
        let (_, utc_hour) = utc_day_and_hour(now_sec);
        let used = self.used_for(spec, now_sec);
        let remaining = spec.daily_clip_limit.saturating_sub(used);
        let in_peak = spec.is_in_peak_pause_utc(utc_hour);
        let blocked_reason = if spec.commercial_status != CommercialStatus::VerifiedCommercial {
            Some("non_commercial".to_owned())
        } else if in_peak {
            Some("flow_peak_pause_15h_18h_wat".to_owned())
        } else if remaining == 0 {
            Some("daily_quota_exhausted".to_owned())
        } else {
            None
        };
        ProviderQuotaStatus {
            id: spec.id.clone(),
            lane: spec.execution_lane.clone(),
            used,
            limit: spec.daily_clip_limit,
            remaining,
            available_now: blocked_reason.is_none(),
            blocked_reason,
        }
    }

    /// Résumé L1 ultra-compact (< 900 o hors champs optionnels, 0 réseau) pour petits agents.
    pub fn pool_status_report(&self, registry: &AiVideoRegistry, now_sec: i64) -> PoolStatusReport {
        let (utc_day, utc_hour) = utc_day_and_hour(now_sec);
        let wat_hour = (utc_hour + 1) % 24;
        let mut providers = Vec::new();
        let mut total_remaining = 0u32;
        let mut flow_peak = false;
        for spec in &registry.providers {
            let st = self.status_for(spec, now_sec);
            if spec.id == "google_flow" && spec.is_in_peak_pause_utc(utc_hour) {
                flow_peak = true;
            }
            if spec.commercial_status == CommercialStatus::VerifiedCommercial
                && matches!(spec.tier.as_str(), "whitelist_primary" | "whitelist_backup")
            {
                total_remaining = total_remaining.saturating_add(st.remaining);
            }
            providers.push(st);
        }
        PoolStatusReport {
            schema_version: 1,
            utc_day,
            wat_hour,
            flow_peak_pause_active: flow_peak,
            total_commercial_remaining_today: total_remaining,
            providers,
        }
    }

    /// Retourne le meilleur upscaler commercial disponible (ex. `upsampler`, 3/j) pour rehausser un clip 480p.
    pub fn recommend_upscaler(&self, registry: &AiVideoRegistry, now_sec: i64) -> Option<String> {
        let mut upscalers: Vec<&AiVideoProviderSpec> = registry
            .providers
            .iter()
            .filter(|spec| {
                spec.commercial_status == CommercialStatus::VerifiedCommercial
                    && spec.tier == "utility_upscaler"
                    && self.status_for(spec, now_sec).available_now
            })
            .collect();
        upscalers.sort_by_key(|p| p.priority);
        upscalers.first().map(|p| p.id.clone())
    }

    /// Sélectionne le meilleur fournisseur commercial disponible maintenant pour un rôle + mode donnés.
    /// Exclut `tier == "utility_upscaler"` (ex. `upsampler`) de la génération primaire afin de préserver
    /// ses crédits pour l'upscale 480p -> 1080p, sauf si explicitement demandé via `preferred_id`.
    pub fn recommend_provider(
        &self,
        registry: &AiVideoRegistry,
        role: AiVideoRole,
        mode: AiVideoMode,
        aspect_ratio: &str,
        preferred_id: Option<&str>,
        now_sec: i64,
    ) -> Option<String> {
        let is_9x16 = aspect_ratio.trim() == "9:16";
        let eligible = |spec: &AiVideoProviderSpec, allow_utility: bool| -> bool {
            spec.commercial_status == CommercialStatus::VerifiedCommercial
                && spec.execution_lane != "external_drive"
                && (allow_utility || spec.tier != "utility_upscaler")
                && spec.supports_role(role)
                && spec.supports_mode(mode)
                && (if is_9x16 { spec.supports_9x16 } else { spec.supports_16x9 })
                && self.status_for(spec, now_sec).available_now
        };
        if let Some(pref) = preferred_id.map(str::trim).filter(|s| !s.is_empty())
            && let Some(spec) = registry.providers.iter().find(|p| p.id == pref)
            && eligible(spec, true)
        {
            return Some(spec.id.clone());
        }
        let mut candidates: Vec<&AiVideoProviderSpec> = registry
            .providers
            .iter()
            .filter(|p| eligible(p, false))
            .collect();
        candidates.sort_by_key(|p| p.priority);
        candidates.first().map(|p| p.id.clone())
    }
}

pub fn quick_pool_status() -> Result<PoolStatusReport, String> {
    let registry = load_builtin_registry()?;
    let store = AiVideoQuotaStore::open_default()?;
    Ok(store.pool_status_report(&registry, now_unix_sec()))
}
