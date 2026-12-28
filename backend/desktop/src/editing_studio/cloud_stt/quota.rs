//! Garde-fou 0 € et compteur local des quotas STT gratuits.
//!
//! Plafonds relevés le 24 décembre 2026. Le compteur ne voit que les appels de ce logiciel :
//! les en-têtes et les codes HTTP des fournisseurs restent l'autorité et posent les pauses.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::CloudSttProviderKind;

pub const FREE_GEMINI_STT_MODEL: &str = "gemini-transcribe-1";
pub const FREE_GROQ_STT_MODEL: &str = "whisper-large-v3-turbo";
pub const FREE_CLOUDFLARE_STT_MODEL: &str = "@cf/openai/whisper-large-v3-turbo";

const GEMINI_REQUESTS_PER_DAY: u32 = 300;
/// Bascule préventive : ces dernières requêtes du jour ne sont jamais consommées.
const GEMINI_REQUESTS_RESERVE: u32 = 5;
const GROQ_REQUESTS_PER_DAY: u32 = 100;
const GROQ_AUDIO_SECONDS_PER_HOUR: f64 = 1_800.0;
const GROQ_AUDIO_SECONDS_PER_DAY: f64 = 7_200.0;
/// Groq facture au moins 10 s par requête.
const GROQ_MIN_BILLED_SECONDS: f64 = 10.0;
const CLOUDFLARE_NEURONS_PER_MINUTE: f64 = 46.63;
const CLOUDFLARE_SAFE_NEURONS_PER_DAY: f64 = 9_500.0;

const HOUR_SEC: i64 = 3_600;
const DAY_SEC: i64 = 86_400;
/// Pause après un HTTP 429 sans `retry-after`.
const DEFAULT_RATE_LIMIT_COOLDOWN_SEC: i64 = 60;
/// Pause quand le fournisseur annonce 0 requête restante : 100 requêtes par jour se
/// rechargent au rythme d'environ une toutes les 15 minutes.
const EXHAUSTED_REQUESTS_COOLDOWN_SEC: i64 = 900;

pub fn assert_free_stt_model(provider: CloudSttProviderKind, model: &str) -> Result<(), String> {
    let allowed: &[&str] = match provider {
        CloudSttProviderKind::GeminiTranscribe1 => &[FREE_GEMINI_STT_MODEL],
        CloudSttProviderKind::GroqWhisperTurbo => &[FREE_GROQ_STT_MODEL, "whisper-large-v3"],
        CloudSttProviderKind::CloudflareWhisperTurbo => &[
            FREE_CLOUDFLARE_STT_MODEL,
            "@cf/openai/whisper-tiny-en",
            "@cf/openai/whisper",
        ],
    };
    if allowed.contains(&model) {
        Ok(())
    } else {
        Err(format!(
            "BILLING_REQUIRED_BLOCKED: Modèle STT '{model}' non autorisé en mode 0 € gratuit."
        ))
    }
}

/// Informations de quota lues dans une réponse HTTP.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RateLimitInfo {
    pub http_status: u16,
    pub remaining_requests: Option<u32>,
    pub retry_after_sec: Option<i64>,
    /// Le fournisseur annonce l'épuisement de l'allocation du jour UTC.
    pub daily_allocation_exhausted: bool,
}

impl RateLimitInfo {
    pub fn from_header_values(
        http_status: u16,
        remaining_requests: Option<&str>,
        retry_after: Option<&str>,
    ) -> Self {
        Self {
            http_status,
            remaining_requests: remaining_requests.and_then(|raw| raw.trim().parse().ok()),
            retry_after_sec: retry_after
                .and_then(|raw| raw.trim().parse::<f64>().ok())
                .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
                .map(|seconds| (seconds.ceil() as i64).clamp(1, DAY_SEC)),
            daily_allocation_exhausted: false,
        }
    }

    fn cooldown_until(&self, now: i64) -> Option<i64> {
        if self.daily_allocation_exhausted {
            return Some((now.div_euclid(DAY_SEC) + 1) * DAY_SEC);
        }
        if self.http_status == 429 {
            return Some(now + self.retry_after_sec.unwrap_or(DEFAULT_RATE_LIMIT_COOLDOWN_SEC));
        }
        (self.remaining_requests == Some(0))
            .then(|| now + self.retry_after_sec.unwrap_or(EXHAUSTED_REQUESTS_COOLDOWN_SEC))
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct AudioMark {
    at_epoch_sec: i64,
    seconds: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct ProviderUsage {
    requests: u32,
    audio_seconds: f64,
    server_remaining_requests: Option<u32>,
    cooldown_until_epoch_sec: i64,
    /// Fenêtre glissante d'une heure, utile au plafond horaire de Groq.
    recent_audio: Vec<AudioMark>,
}

impl ProviderUsage {
    fn audio_last_hour(&self, now: i64) -> f64 {
        self.recent_audio
            .iter()
            .filter(|mark| now - mark.at_epoch_sec < HOUR_SEC)
            .map(|mark| mark.seconds)
            .sum()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct QuotaState {
    utc_day: String,
    gemini: ProviderUsage,
    groq: ProviderUsage,
    cloudflare: ProviderUsage,
}

impl QuotaState {
    fn usage(&self, provider: CloudSttProviderKind) -> &ProviderUsage {
        match provider {
            CloudSttProviderKind::GeminiTranscribe1 => &self.gemini,
            CloudSttProviderKind::GroqWhisperTurbo => &self.groq,
            CloudSttProviderKind::CloudflareWhisperTurbo => &self.cloudflare,
        }
    }

    fn usage_mut(&mut self, provider: CloudSttProviderKind) -> &mut ProviderUsage {
        match provider {
            CloudSttProviderKind::GeminiTranscribe1 => &mut self.gemini,
            CloudSttProviderKind::GroqWhisperTurbo => &mut self.groq,
            CloudSttProviderKind::CloudflareWhisperTurbo => &mut self.cloudflare,
        }
    }

    /// Remet les compteurs du jour à zéro. Une pause ou une fenêtre horaire encore active
    /// survit à minuit : elle dépend de l'heure réelle, pas de la date.
    fn rolled_to(mut self, now: i64) -> Self {
        let today = utc_day(now);
        if self.utc_day != today {
            for usage in [&mut self.gemini, &mut self.groq, &mut self.cloudflare] {
                usage.requests = 0;
                usage.audio_seconds = 0.0;
                usage.server_remaining_requests = None;
            }
            self.utc_day = today;
        }
        for usage in [&mut self.gemini, &mut self.groq, &mut self.cloudflare] {
            usage
                .recent_audio
                .retain(|mark| now - mark.at_epoch_sec < HOUR_SEC);
        }
        self
    }
}

/// Vue lecture seule structurée des compteurs STT 0 € pour le panneau Quotas unifié.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudSttProviderQuotaSnapshot {
    pub id: &'static str,
    pub label: &'static str,
    pub used_percent: f64,
    pub summary: String,
    pub in_cooldown: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudSttQuotaSnapshot {
    pub utc_day: String,
    pub providers: Vec<CloudSttProviderQuotaSnapshot>,
}

pub fn now_epoch_sec() -> i64 {
    time::OffsetDateTime::now_utc().unix_timestamp()
}

/// Date UTC `YYYY-MM-DD`.
pub fn utc_day(epoch_sec: i64) -> String {
    let date = time::OffsetDateTime::from_unix_timestamp(epoch_sec)
        .unwrap_or(time::OffsetDateTime::UNIX_EPOCH)
        .date();
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

/// Secondes réellement décomptées par le fournisseur pour une tranche.
pub fn billed_seconds(provider: CloudSttProviderKind, audio_seconds: f64) -> f64 {
    match provider {
        CloudSttProviderKind::GroqWhisperTurbo => audio_seconds.max(GROQ_MIN_BILLED_SECONDS),
        _ => audio_seconds.max(0.0),
    }
}

fn neurons_for(audio_seconds: f64) -> f64 {
    audio_seconds / 60.0 * CLOUDFLARE_NEURONS_PER_MINUTE
}

pub struct CloudSttQuotaStore {
    path: PathBuf,
    state: QuotaState,
}

impl CloudSttQuotaStore {
    pub fn load() -> Result<Self, String> {
        let path = crate::desktop_data::root()?
            .join("editing-studio")
            .join("cloud-stt-quotas.json");
        Ok(Self::load_from(path))
    }

    /// Un fichier absent ou illisible repart de zéro : le fournisseur garde son propre décompte
    /// et le mode gratuit ne peut pas engager de dépense.
    pub fn load_from(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let state = read_state(&path);
        Self { path, state }
    }

    pub fn in_cooldown(&self, provider: CloudSttProviderKind, now: i64) -> bool {
        self.state.usage(provider).cooldown_until_epoch_sec > now
    }

    /// Instantané typé lecture seule des 3 moteurs STT gratuits du jour UTC.
    pub fn snapshot(&self, now: i64) -> CloudSttQuotaSnapshot {
        let state = self.state.clone().rolled_to(now);
        let gemini_pct = (f64::from(state.gemini.requests) / f64::from(GEMINI_REQUESTS_PER_DAY)
            * 100.0)
            .clamp(0.0, 100.0);
        let groq_req_pct =
            f64::from(state.groq.requests) / f64::from(GROQ_REQUESTS_PER_DAY) * 100.0;
        let groq_day_pct = state.groq.audio_seconds / GROQ_AUDIO_SECONDS_PER_DAY * 100.0;
        let groq_hour_pct = state.groq.audio_last_hour(now) / GROQ_AUDIO_SECONDS_PER_HOUR * 100.0;
        let groq_pct = groq_req_pct.max(groq_day_pct).max(groq_hour_pct).clamp(0.0, 100.0);
        let cf_neurons = neurons_for(state.cloudflare.audio_seconds);
        let cf_pct = (cf_neurons / CLOUDFLARE_SAFE_NEURONS_PER_DAY * 100.0).clamp(0.0, 100.0);

        CloudSttQuotaSnapshot {
            utc_day: state.utc_day,
            providers: vec![
                CloudSttProviderQuotaSnapshot {
                    id: "gemini_stt",
                    label: "Gemini STT",
                    used_percent: (gemini_pct * 10.0).round() / 10.0,
                    summary: format!("{}/{GEMINI_REQUESTS_PER_DAY} req/j", state.gemini.requests),
                    in_cooldown: state.gemini.cooldown_until_epoch_sec > now,
                },
                CloudSttProviderQuotaSnapshot {
                    id: "groq_stt",
                    label: "Groq Whisper",
                    used_percent: (groq_pct * 10.0).round() / 10.0,
                    summary: format!(
                        "{}/{GROQ_REQUESTS_PER_DAY} req · {:.0}/120 min",
                        state.groq.requests,
                        state.groq.audio_seconds / 60.0
                    ),
                    in_cooldown: state.groq.cooldown_until_epoch_sec > now,
                },
                CloudSttProviderQuotaSnapshot {
                    id: "cloudflare_stt",
                    label: "Cloudflare STT",
                    used_percent: (cf_pct * 10.0).round() / 10.0,
                    summary: format!(
                        "{cf_neurons:.0}/{CLOUDFLARE_SAFE_NEURONS_PER_DAY:.0} Neurons"
                    ),
                    in_cooldown: state.cloudflare.cooldown_until_epoch_sec > now,
                },
            ],
        }
    }

    /// Refuse à l'avance un lot de `requests` appels totalisant `audio_seconds` décomptées.
    pub fn check_available(
        &self,
        provider: CloudSttProviderKind,
        requests: u32,
        audio_seconds: f64,
        now: i64,
    ) -> Result<(), String> {
        let state = self.state.clone().rolled_to(now);
        let usage = state.usage(provider);
        let pause = usage.cooldown_until_epoch_sec - now;
        if pause > 0 {
            return Err(format!("en pause de quota encore {pause} s"));
        }
        match provider {
            CloudSttProviderKind::GeminiTranscribe1 => {
                let remaining = GEMINI_REQUESTS_PER_DAY.saturating_sub(usage.requests);
                if remaining <= GEMINI_REQUESTS_RESERVE || remaining < requests {
                    return Err(format!(
                        "quota gratuit du jour presque épuisé ({remaining} requêtes restantes)"
                    ));
                }
            }
            CloudSttProviderKind::GroqWhisperTurbo => {
                let remaining = GROQ_REQUESTS_PER_DAY.saturating_sub(usage.requests);
                if remaining < requests.max(1) {
                    return Err("quota gratuit de 100 requêtes par jour atteint".to_owned());
                }
                if usage.audio_last_hour(now) + audio_seconds > GROQ_AUDIO_SECONDS_PER_HOUR {
                    return Err("quota gratuit de 30 min d'audio par heure dépassé".to_owned());
                }
                if usage.audio_seconds + audio_seconds > GROQ_AUDIO_SECONDS_PER_DAY {
                    return Err("quota gratuit de 2 h d'audio par jour dépassé".to_owned());
                }
            }
            CloudSttProviderKind::CloudflareWhisperTurbo => {
                if neurons_for(usage.audio_seconds + audio_seconds)
                    > CLOUDFLARE_SAFE_NEURONS_PER_DAY
                {
                    return Err("quota gratuit du jour dépassé (marge à 9 500 Neurons)".to_owned());
                }
            }
        }
        Ok(())
    }

    /// Enregistre une réponse HTTP reçue. `audio_seconds` vaut 0 quand rien n'a été transcrit.
    /// Le fichier est relu juste avant l'écriture, car l'interface et la CLI le partagent.
    pub fn record_response(
        &mut self,
        provider: CloudSttProviderKind,
        audio_seconds: f64,
        rate: &RateLimitInfo,
        now: i64,
    ) -> Result<(), String> {
        let mut state = read_state(&self.path).rolled_to(now);
        let usage = state.usage_mut(provider);
        usage.requests = usage.requests.saturating_add(1);
        if audio_seconds > 0.0 {
            usage.audio_seconds += audio_seconds;
            usage.recent_audio.push(AudioMark {
                at_epoch_sec: now,
                seconds: audio_seconds,
            });
        }
        if rate.remaining_requests.is_some() {
            usage.server_remaining_requests = rate.remaining_requests;
        }
        if let Some(until) = rate.cooldown_until(now) {
            usage.cooldown_until_epoch_sec = usage.cooldown_until_epoch_sec.max(until);
        }
        // L'état en mémoire suit même si l'écriture échoue : la cascade en cours reste protégée.
        self.state = state;
        write_state(&self.path, &self.state)
    }

    pub fn remaining_hint(&self, provider: CloudSttProviderKind, now: i64) -> String {
        let state = self.state.clone().rolled_to(now);
        let usage = state.usage(provider);
        let mut hint = match provider {
            CloudSttProviderKind::GeminiTranscribe1 => format!(
                "{}/{GEMINI_REQUESTS_PER_DAY} requêtes restantes aujourd'hui (UTC)",
                GEMINI_REQUESTS_PER_DAY.saturating_sub(usage.requests)
            ),
            CloudSttProviderKind::GroqWhisperTurbo => {
                let local = GROQ_REQUESTS_PER_DAY.saturating_sub(usage.requests);
                let remaining = usage
                    .server_remaining_requests
                    .map_or(local, |server| server.min(local));
                format!(
                    "{remaining}/{GROQ_REQUESTS_PER_DAY} requêtes, {:.0} min d'audio cette heure, {:.0} min aujourd'hui (UTC)",
                    (GROQ_AUDIO_SECONDS_PER_HOUR - usage.audio_last_hour(now)).max(0.0) / 60.0,
                    (GROQ_AUDIO_SECONDS_PER_DAY - usage.audio_seconds).max(0.0) / 60.0
                )
            }
            CloudSttProviderKind::CloudflareWhisperTurbo => {
                let left =
                    (CLOUDFLARE_SAFE_NEURONS_PER_DAY - neurons_for(usage.audio_seconds)).max(0.0);
                format!(
                    "{left:.0} Neurons, soit {:.0} min d'audio restantes aujourd'hui (UTC)",
                    left / CLOUDFLARE_NEURONS_PER_MINUTE
                )
            }
        };
        let pause = usage.cooldown_until_epoch_sec - now;
        if pause > 0 {
            hint.push_str(&format!(" ; en pause {pause} s"));
        }
        hint
    }
}

fn read_state(path: &Path) -> QuotaState {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn write_state(path: &Path, state: &QuotaState) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Dossier des quotas STT impossible à créer : {error}"))?;
    }
    let raw = serde_json::to_string_pretty(state)
        .map_err(|error| format!("Quotas STT non sérialisables : {error}"))?;
    let tmp = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4().simple()));
    std::fs::write(&tmp, raw)
        .and_then(|()| std::fs::rename(&tmp, path))
        .map_err(|error| {
            let _ = std::fs::remove_file(&tmp);
            format!("Écriture des quotas STT impossible : {error}")
        })
}
