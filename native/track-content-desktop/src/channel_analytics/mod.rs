//! Cockpit analytique multi-plateformes unifié (YouTube + TikTok).
//!
//! Principes verrouillés (Lots C2a, C3, C2b) :
//! - **1 chaîne = 1 plateforme (`youtube` | `tiktok`)**, jamais `"multi"`.
//! - **Voie principale sans risque anti-bot et 0 Mo CEF** : APIs officielles
//!   YouTube (Analytics v2 + Reporting v1 différé) et import natif CSV TikTok Studio.
//! - **Boucle fermée Studio <-> Plateforme** : détection déterministe des chutes
//!   de rétention et jointure sur les clips réels de la composition.

pub mod csv_table;
pub mod google_api;
pub mod overview;
pub mod post_mortem;
pub mod probes;
pub mod store;
pub mod sync;
pub mod tiktok_csv;
pub mod youtube_api;
pub mod youtube_oauth;
pub mod youtube_reporting;

#[cfg(test)]
mod tests;

use crate::workspace_hub::{ChannelRecord, WorkspaceBootstrapSummary, store::WorkspaceHubStore};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Planchers statistiques de l'Audience Drift Guard (évite les faux positifs).
pub const DRIFT_MIN_YOUTUBE_IMPRESSIONS: u64 = 1_000;
pub const DRIFT_MIN_TIKTOK_VIEWS: u64 = 500;
pub const DRIFT_MIN_VIDEO_AGE_MS: i64 = 72 * 60 * 60 * 1_000;
pub const DRIFT_MIN_CONSECUTIVE_VIDEOS: usize = 3;
pub const DRIFT_SUBS_PER_1K_WARNING: f64 = 5.0;
pub const RETENTION_DROP_THRESHOLD_PTS: f64 = 8.0;
pub const DURATION_DRIFT_WARNING_US: i64 = 1_500_000;
/// Une musique ou un fond couvre tout le montage : au-delà, la liste n’éclaire plus la chute.
const MAX_CLIPS_PER_DROP: usize = 12;
/// En dessous, l’accroche se joue en 3 s, même sur YouTube.
pub const SHORT_VIDEO_MAX_US: i64 = 90_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalyticsPlatform {
    Youtube,
    Tiktok,
}

impl AnalyticsPlatform {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Youtube => "youtube",
            Self::Tiktok => "tiktok",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Youtube => "YouTube",
            Self::Tiktok => "TikTok",
        }
    }

    /// Instant où l’accroche est jugée : 30 s sur YouTube, 3 s sur TikTok et les vidéos courtes.
    pub fn hook_seconds(self, published_duration_us: Option<i64>) -> f64 {
        let short = published_duration_us.is_some_and(|duration| duration < SHORT_VIDEO_MAX_US);
        if self == Self::Tiktok || short { 3.0 } else { 30.0 }
    }

    pub fn parse(raw: &str) -> Result<Self, AnalyticsError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "youtube" => Ok(Self::Youtube),
            "tiktok" => Ok(Self::Tiktok),
            other => Err(AnalyticsError::new(
                "invalid_platform",
                format!("Plateforme analytique non prise en charge : « {other} » (attendu : youtube ou tiktok)."),
            )),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnalyticsError {
    pub code: &'static str,
    pub message: String,
}

impl AnalyticsError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for AnalyticsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

pub type AnalyticsResult<T> = Result<T, AnalyticsError>;

fn workspace() -> AnalyticsResult<WorkspaceBootstrapSummary> {
    WorkspaceHubStore::open()
        .and_then(|hub| hub.bootstrap_summary())
        .map_err(|error| AnalyticsError::new(error.code, error.message))
}

/// Chaîne du compte actif visée par une commande analytique.
#[derive(Clone, Debug)]
pub struct ChannelScope {
    pub account_id: String,
    pub channel: ChannelRecord,
    pub platform: AnalyticsPlatform,
    /// Compte protégé par un code et verrouillé : lire reste permis, écrire non.
    pub locked: bool,
}

impl ChannelScope {
    /// Sans référence, prend la chaîne active ; accepte un identifiant ou un slug.
    pub fn load(reference: Option<&str>) -> AnalyticsResult<Self> {
        Self::select(&workspace()?, reference)
    }

    pub fn select(
        summary: &WorkspaceBootstrapSummary,
        reference: Option<&str>,
    ) -> AnalyticsResult<Self> {
        let wanted = reference
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(&summary.active_channel.channel_id);
        let selected = summary
            .channels
            .iter()
            .find(|channel| channel.channel_id == wanted || channel.slug == wanted)
            .ok_or_else(|| {
                AnalyticsError::new(
                    "channel_not_found",
                    format!("La chaîne « {wanted} » n’appartient pas au compte actif."),
                )
            })?;
        // Lorsqu'une niche éditoriale est reliée à une chaîne parente, ses mesures
        // d'audience et sa connexion OAuth YouTube appartiennent à cette chaîne parente.
        let channel = selected
            .parent_channels
            .iter()
            .find(|parent| parent.is_primary)
            .or_else(|| selected.parent_channels.first())
            .and_then(|parent| {
                summary
                    .channels
                    .iter()
                    .find(|candidate| candidate.channel_id == parent.channel_id)
            })
            .unwrap_or(selected);
        Ok(Self {
            account_id: summary.active_account.account_id.clone(),
            platform: AnalyticsPlatform::parse(&channel.platform)?,
            channel: channel.clone(),
            locked: summary.locked && summary.active_account.has_pin,
        })
    }

    /// À appeler avant tout fichier, réseau ou écriture.
    pub fn ensure_unlocked(&self) -> AnalyticsResult<()> {
        if !self.locked {
            return Ok(());
        }
        Err(AnalyticsError::new(
            "account_locked",
            "Le compte est verrouillé; déverrouillez-le avant de modifier l’audience.",
        ))
    }

    pub fn require(&self, platform: AnalyticsPlatform) -> AnalyticsResult<()> {
        if self.platform == platform {
            return Ok(());
        }
        Err(AnalyticsError::new(
            "platform_mismatch",
            format!(
                "« {} » est une chaîne {} : cette action concerne {}.",
                self.channel.name,
                self.platform.label(),
                platform.label()
            ),
        ))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RetentionPoint {
    /// Position normalisée dans la vidéo (`0.0..=1.0`).
    pub ratio: f64,
    /// Pourcentage d'audience encore présente (`0.0..=100.0`, ou >100 en cas de replay).
    pub watch_pct: f64,
    /// Performance relative YouTube (`0.0..=1.0`, optionnelle).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relative_performance: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelAnalyticsSnapshot {
    pub snapshot_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub platform: AnalyticsPlatform,
    pub source_kind: String,
    /// `None` : total depuis la publication des vidéos importées, pas une période.
    pub period_days: Option<u32>,
    pub views: u64,
    // `None` : la source ne donne pas ce chiffre. Il ne vaut jamais zéro par défaut.
    pub watch_minutes: Option<f64>,
    pub avg_view_duration_sec: Option<f64>,
    pub avg_view_percentage: Option<f64>,
    pub completion_rate_pct: Option<f64>,
    pub impressions: Option<u64>,
    pub ctr_pct: Option<f64>,
    pub subscribers_gained: Option<i64>,
    pub subscribers_lost: Option<i64>,
    /// Médiane des vues des 20 dernières vidéos.
    pub median_recent_views: Option<u64>,
    pub captured_at_ms: i64,
    #[serde(default)]
    pub extra_json: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoAnalyticsSnapshot {
    pub account_id: String,
    pub channel_id: String,
    pub platform: AnalyticsPlatform,
    pub external_video_id: String,
    pub source_kind: String,
    pub title: String,
    // Liens lus dans le plan de chaîne au moment de la lecture, jamais recopiés.
    pub pillar_id: Option<String>,
    pub linked_project_id: Option<String>,
    pub linked_plan_item_id: Option<String>,
    pub published_at_ms: Option<i64>,
    pub published_duration_us: Option<i64>,
    pub views: Option<u64>,
    pub impressions: Option<u64>,
    pub ctr_pct: Option<f64>,
    pub avg_view_duration_sec: Option<f64>,
    pub avg_view_percentage: Option<f64>,
    pub hook_hold_pct: Option<f64>,
    pub completion_rate_pct: Option<f64>,
    pub subscribers_gained: Option<i64>,
    pub saves_per_1k: Option<f64>,
    pub shares_per_1k: Option<f64>,
    pub search_traffic_pct: Option<f64>,
    pub retention_curve: Vec<RetentionPoint>,
    pub traffic_sources_json: Value,
    pub captured_at_ms: i64,
}

impl VideoAnalyticsSnapshot {
    /// Vidéo identifiée dont aucun chiffre n’est encore connu.
    pub fn unknown(
        account_id: &str,
        channel_id: &str,
        platform: AnalyticsPlatform,
        external_video_id: String,
    ) -> Self {
        Self {
            account_id: account_id.to_owned(),
            channel_id: channel_id.to_owned(),
            platform,
            external_video_id,
            source_kind: String::new(),
            title: String::new(),
            pillar_id: None,
            linked_project_id: None,
            linked_plan_item_id: None,
            published_at_ms: None,
            published_duration_us: None,
            views: None,
            impressions: None,
            ctr_pct: None,
            avg_view_duration_sec: None,
            avg_view_percentage: None,
            hook_hold_pct: None,
            completion_rate_pct: None,
            subscribers_gained: None,
            saves_per_1k: None,
            shares_per_1k: None,
            search_traffic_pct: None,
            retention_curve: Vec::new(),
            traffic_sources_json: Value::Object(serde_json::Map::new()),
            captured_at_ms: now_ms(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RetentionDrop {
    pub start_ratio: f64,
    pub end_ratio: f64,
    pub start_us: i64,
    pub end_us: i64,
    pub from_pct: f64,
    pub to_pct: f64,
    pub drop_pts: f64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineClipSpan {
    pub clip_id: String,
    pub track_id: String,
    pub kind: String,
    pub label: String,
    pub start_us: i64,
    pub end_us: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PostMortemDropMatch {
    pub drop: RetentionDrop,
    /// Clips présents pendant la chute, les plus courts d’abord : ils situent le mieux le moment.
    pub overlapping_clips: Vec<TimelineClipSpan>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub omitted_clips: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PostMortemReport {
    pub channel_id: String,
    pub platform: AnalyticsPlatform,
    pub external_video_id: String,
    pub title: String,
    pub linked_project_id: Option<String>,
    pub published_duration_us: i64,
    pub composition_duration_us: Option<i64>,
    pub duration_drift_warning: bool,
    pub views: Option<u64>,
    pub hook_sec: f64,
    pub hook_hold_pct: Option<f64>,
    pub ctr_pct: Option<f64>,
    pub search_traffic_pct: Option<f64>,
    /// `false` : aucune courbe enregistrée, donc aucune conclusion sur les chutes.
    pub has_retention_curve: bool,
    pub top_drops: Vec<PostMortemDropMatch>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DriftStatus {
    InsufficientData,
    Healthy,
    Warning,
    SplitRecommended,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PillarDriftReport {
    pub pillar_id: String,
    pub platform: AnalyticsPlatform,
    pub eligible_videos: usize,
    pub avg_subs_per_1k: Option<f64>,
    pub avg_hook_hold_pct: Option<f64>,
    pub avg_ctr_pct: Option<f64>,
    pub status: DriftStatus,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PulseChannelCompact {
    pub id: String,
    pub name: String,
    pub platform: AnalyticsPlatform,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cef_session: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_id: Option<String>,
    pub auth_state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub views_28d: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ctr_pct: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apv_pct: Option<f64>,
    pub alerts: Vec<String>,
}

/// Contrat L1 ultra-compact (`< 1 400 o` / `< 350 tokens`) pour les petits agents.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsPulseSummary {
    pub schema_version: u32,
    pub active_channel_id: Option<String>,
    pub channels: Vec<PulseChannelCompact>,
    /// Chaînes retirées pour tenir dans le budget ; `--channel <id>` les affiche.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub omitted_channels: usize,
    pub recipes: Vec<String>,
}

/// Trait extensible d'adaptateur analytique par plateforme (YouTube API, TikTok CSV/API).
pub trait ChannelAnalyticsProvider {
    fn platform(&self) -> AnalyticsPlatform;
    fn source_kind(&self) -> &'static str;
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Détecte jusqu'à `max_drops` chutes brutales de rétention (`>= 8 pts` par fenêtre de `~5 %`).
pub fn detect_top_retention_drops(
    curve: &[RetentionPoint],
    published_duration_us: i64,
    max_drops: usize,
) -> Vec<RetentionDrop> {
    if curve.len() < 2 || published_duration_us <= 0 || max_drops == 0 {
        return Vec::new();
    }
    let mut sorted = curve.to_vec();
    sorted.sort_by(|a, b| a.ratio.total_cmp(&b.ratio));

    let mut candidates = Vec::new();
    for i in 0..sorted.len() {
        let start = &sorted[i];
        // Cherche le premier point au moins +4% plus loin (fenêtre ~5%).
        let Some(end) = sorted[i + 1..].iter().find(|p| p.ratio - start.ratio >= 0.04) else {
            continue;
        };
        if end.ratio - start.ratio > 0.12 {
            continue;
        }
        let drop_pts = start.watch_pct - end.watch_pct;
        if drop_pts >= RETENTION_DROP_THRESHOLD_PTS {
            candidates.push(RetentionDrop {
                start_ratio: start.ratio,
                end_ratio: end.ratio,
                start_us: (start.ratio.clamp(0.0, 1.0) * published_duration_us as f64).round() as i64,
                end_us: (end.ratio.clamp(0.0, 1.0) * published_duration_us as f64).round() as i64,
                from_pct: (start.watch_pct * 10.0).round() / 10.0,
                to_pct: (end.watch_pct * 10.0).round() / 10.0,
                drop_pts: (drop_pts * 10.0).round() / 10.0,
            });
        }
    }

    candidates.sort_by(|a, b| b.drop_pts.total_cmp(&a.drop_pts));
    // Déduplique les fenêtres chevauchantes afin de garder des moments distincts.
    let mut selected: Vec<RetentionDrop> = Vec::new();
    for candidate in candidates {
        let overlaps = selected
            .iter()
            .any(|kept| candidate.start_ratio < kept.end_ratio && candidate.end_ratio > kept.start_ratio);
        if !overlaps {
            selected.push(candidate);
            if selected.len() >= max_drops {
                break;
            }
        }
    }
    selected
}

/// Joint les chutes détectées sur la durée publiée avec les clips réels de la timeline.
pub fn build_post_mortem_report(
    snapshot: &VideoAnalyticsSnapshot,
    composition_duration_us: Option<i64>,
    clips: &[TimelineClipSpan],
) -> PostMortemReport {
    let published_duration_us = snapshot
        .published_duration_us
        .filter(|d| *d > 0)
        .or(composition_duration_us)
        .unwrap_or(0);
    let duration_drift_warning = match (snapshot.published_duration_us, composition_duration_us) {
        (Some(pub_us), Some(comp_us)) if pub_us > 0 && comp_us > 0 => {
            (pub_us - comp_us).abs() > DURATION_DRIFT_WARNING_US
        }
        _ => false,
    };

    let drops = detect_top_retention_drops(&snapshot.retention_curve, published_duration_us, 3);
    let top_drops = drops
        .into_iter()
        .map(|drop| {
            let mut overlapping_clips: Vec<TimelineClipSpan> = clips
                .iter()
                .filter(|clip| clip.start_us < drop.end_us && clip.end_us > drop.start_us)
                .cloned()
                .collect();
            overlapping_clips.sort_by_key(|clip| clip.end_us - clip.start_us);
            let omitted_clips = overlapping_clips.len().saturating_sub(MAX_CLIPS_PER_DROP);
            overlapping_clips.truncate(MAX_CLIPS_PER_DROP);
            PostMortemDropMatch {
                drop,
                overlapping_clips,
                omitted_clips,
            }
        })
        .collect();

    PostMortemReport {
        channel_id: snapshot.channel_id.clone(),
        platform: snapshot.platform,
        external_video_id: snapshot.external_video_id.clone(),
        title: snapshot.title.clone(),
        linked_project_id: snapshot.linked_project_id.clone(),
        published_duration_us,
        composition_duration_us,
        duration_drift_warning,
        views: snapshot.views,
        hook_sec: snapshot.platform.hook_seconds(snapshot.published_duration_us),
        hook_hold_pct: snapshot.hook_hold_pct,
        ctr_pct: snapshot.ctr_pct,
        search_traffic_pct: snapshot.search_traffic_pct,
        has_retention_curve: !snapshot.retention_curve.is_empty(),
        top_drops,
    }
}

/// Évalue la dérive d'audience d'un pilier en appliquant des planchers statistiques stricts.
pub fn evaluate_pillar_drift(
    pillar_id: &str,
    platform: AnalyticsPlatform,
    videos: &[VideoAnalyticsSnapshot],
    now_epoch_ms: i64,
) -> PillarDriftReport {
    // Sans nombre de vues ou d’abonnés connu, une vidéo ne prouve aucune dérive.
    let mut eligible: Vec<(&VideoAnalyticsSnapshot, f64)> = videos
        .iter()
        .filter(|v| v.pillar_id.as_deref() == Some(pillar_id))
        .filter(|v| {
            let age_ok = v
                .published_at_ms
                .is_some_and(|pub_ms| now_epoch_ms.saturating_sub(pub_ms) >= DRIFT_MIN_VIDEO_AGE_MS);
            let views = v.views.unwrap_or(0);
            let sample_ok = match platform {
                AnalyticsPlatform::Youtube => {
                    v.impressions.unwrap_or(0) >= DRIFT_MIN_YOUTUBE_IMPRESSIONS
                        || views >= DRIFT_MIN_YOUTUBE_IMPRESSIONS
                }
                AnalyticsPlatform::Tiktok => views >= DRIFT_MIN_TIKTOK_VIEWS,
            };
            age_ok && sample_ok
        })
        .filter_map(|v| {
            let views = v.views.filter(|views| *views > 0)?;
            Some((v, v.subscribers_gained? as f64 / views as f64 * 1_000.0))
        })
        .collect();

    eligible.sort_by_key(|(v, _)| std::cmp::Reverse(v.published_at_ms.unwrap_or(0)));
    let window: Vec<(&VideoAnalyticsSnapshot, f64)> = eligible.into_iter().take(5).collect();

    if window.len() < DRIFT_MIN_CONSECUTIVE_VIDEOS {
        return PillarDriftReport {
            pillar_id: pillar_id.to_owned(),
            platform,
            eligible_videos: window.len(),
            avg_subs_per_1k: None,
            avg_hook_hold_pct: None,
            avg_ctr_pct: None,
            status: DriftStatus::InsufficientData,
            reason: format!(
                "Échantillon insuffisant : {}/{} vidéos publiées depuis 72 h avec assez de vues et un gain d’abonnés connu.",
                window.len(),
                DRIFT_MIN_CONSECUTIVE_VIDEOS
            ),
        };
    }

    let avg_subs_per_1k = window.iter().map(|(_, ratio)| ratio).sum::<f64>() / window.len() as f64;
    let avg_hook = average_opt(window.iter().filter_map(|(v, _)| v.hook_hold_pct));
    let avg_ctr = average_opt(window.iter().filter_map(|(v, _)| v.ctr_pct));

    let low_streak = window
        .iter()
        .take_while(|(_, ratio)| *ratio < DRIFT_SUBS_PER_1K_WARNING)
        .count();

    let (status, reason) = if low_streak >= 5 {
        (
            DriftStatus::SplitRecommended,
            format!(
                "5 vidéos consécutives sous 5 abonnés / 1 000 vues (moyenne {:.1}/1K) : envisager une scission vers une chaîne dédiée.",
                avg_subs_per_1k
            ),
        )
    } else if low_streak >= DRIFT_MIN_CONSECUTIVE_VIDEOS {
        (
            DriftStatus::Warning,
            format!(
                "{low_streak} vidéos consécutives sous 5 abonnés / 1 000 vues (moyenne {:.1}/1K) : revoir le packaging ou le hook du pilier.",
                avg_subs_per_1k
            ),
        )
    } else {
        (
            DriftStatus::Healthy,
            format!("Pilier sain (moyenne {:.1} abonnés / 1 000 vues).", avg_subs_per_1k),
        )
    };

    PillarDriftReport {
        pillar_id: pillar_id.to_owned(),
        platform,
        eligible_videos: window.len(),
        avg_subs_per_1k: Some((avg_subs_per_1k * 100.0).round() / 100.0),
        avg_hook_hold_pct: avg_hook.map(|v| (v * 10.0).round() / 10.0),
        avg_ctr_pct: avg_ctr.map(|v| (v * 100.0).round() / 100.0),
        status,
        reason,
    }
}

fn average_opt(values: impl Iterator<Item = f64>) -> Option<f64> {
    let mut sum = 0.0;
    let mut count = 0usize;
    for value in values {
        if value.is_finite() {
            sum += value;
            count += 1;
        }
    }
    (count > 0).then(|| sum / count as f64)
}
