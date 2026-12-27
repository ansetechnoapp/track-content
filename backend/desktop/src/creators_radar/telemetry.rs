//! Calculs déterministes purs de télémétrie créateur (cadence, fraîcheur, vélocité, audit tri-pôles).

use serde::{Deserialize, Serialize};

use super::{CreatorRecord, RadarError, RadarResult, REFERENCE_TIERS};

const MS_PER_DAY: f64 = 86_400_000.0;
const MS_PER_DAY_I64: i64 = 86_400_000;

#[derive(Clone, Debug, PartialEq)]
pub struct CreatorTelemetry {
    pub last_upload_at_ms: Option<i64>,
    pub median_upload_interval_days: Option<f64>,
    pub uploads_last_30d: u32,
    pub uploads_last_90d: u32,
    pub freshness_status: String,
    pub growth_velocity_score: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TierHealthSummary {
    pub tier: String,
    pub target_min: usize,
    pub total: usize,
    pub fresh: usize,
    pub slow: usize,
    pub stale: usize,
    pub unknown: usize,
    pub default_cadence_days: u32,
    pub meets_target: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatorHealthAlert {
    pub creator_id: String,
    pub title: String,
    pub reference_tier: String,
    pub market_lang: String,
    pub days_since_last_upload: Option<f64>,
    pub median_upload_interval_days: Option<f64>,
    pub freshness_status: String,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RadarHealthReport {
    pub account_id: String,
    pub channel_id: String,
    pub channel_name: String,
    pub niche_topic: String,
    pub evaluated_at_ms: i64,
    pub total_creators: usize,
    pub fresh_count: usize,
    pub slow_count: usize,
    pub stale_count: usize,
    pub unknown_count: usize,
    pub tiers: Vec<TierHealthSummary>,
    pub stale_creators: Vec<CreatorHealthAlert>,
    pub slow_us_vanguard_creators: Vec<CreatorHealthAlert>,
    pub ready_for_tri_tier_synthesis: bool,
    pub recommendations: Vec<String>,
}

pub fn validate_reference_tier(raw: &str) -> RadarResult<&'static str> {
    match raw.trim() {
        "local_leaders" => Ok("local_leaders"),
        "us_vanguard" => Ok("us_vanguard"),
        "rising_challengers" => Ok("rising_challengers"),
        other => Err(RadarError::new(
            "invalid_params",
            format!(
                "Pôle de référence invalide `{other}` (attendu : local_leaders, us_vanguard ou rising_challengers)."
            ),
        )),
    }
}

pub fn normalize_market_lang(raw: &str) -> RadarResult<String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    let len = trimmed.len();
    if !(2..=12).contains(&len)
        || !trimmed
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
    {
        return Err(RadarError::new(
            "invalid_params",
            format!(
                "Code langue marché invalide `{raw}` (attendu : 2 à 12 caractères ASCII alphanumériques ou `-`)."
            ),
        ));
    }
    Ok(trimmed)
}

pub fn validate_cadence_target_days(days: u32) -> RadarResult<u32> {
    if !(1..=90).contains(&days) {
        return Err(RadarError::new(
            "invalid_params",
            format!("Cadence cible invalide `{days}` (attendu : 1..=90 jours)."),
        ));
    }
    Ok(days)
}

pub fn default_cadence_for_tier(tier: &str) -> u32 {
    match tier {
        "local_leaders" => 21,
        "rising_challengers" => 14,
        _ => 7,
    }
}

pub fn target_min_for_tier(tier: &str) -> usize {
    match tier {
        "local_leaders" | "rising_challengers" => 3,
        _ => 5,
    }
}

fn median_f64(sorted: &[f64]) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        Some(sorted[mid])
    } else {
        Some((sorted[mid - 1] + sorted[mid]) / 2.0)
    }
}

pub fn compute_creator_telemetry(
    reference_tier: &str,
    cadence_target_days: Option<u32>,
    subscriber_count: Option<i64>,
    long_form_videos: &[(i64, i64)],
    now_ms: i64,
) -> CreatorTelemetry {
    let mut videos: Vec<(i64, i64)> = long_form_videos
        .iter()
        .copied()
        .filter(|(published_at_ms, _)| *published_at_ms > 0)
        .collect();
    if videos.is_empty() {
        return CreatorTelemetry {
            last_upload_at_ms: None,
            median_upload_interval_days: None,
            uploads_last_30d: 0,
            uploads_last_90d: 0,
            freshness_status: "unknown".to_owned(),
            growth_velocity_score: 0.0,
        };
    }

    videos.sort_by(|a, b| b.0.cmp(&a.0));
    let last_upload_at_ms = videos[0].0;
    let days_since_last = ((now_ms - last_upload_at_ms).max(0) as f64) / MS_PER_DAY;
    let cutoff_30d = now_ms - 30 * MS_PER_DAY_I64;
    let cutoff_90d = now_ms - 90 * MS_PER_DAY_I64;
    let uploads_last_30d = videos.iter().filter(|(ts, _)| *ts >= cutoff_30d).count() as u32;
    let uploads_last_90d = videos.iter().filter(|(ts, _)| *ts >= cutoff_90d).count() as u32;

    let median_upload_interval_days = if videos.len() >= 2 {
        let mut intervals: Vec<f64> = videos
            .windows(2)
            .map(|pair| ((pair[0].0 - pair[1].0).max(0) as f64) / MS_PER_DAY)
            .collect();
        intervals.sort_by(|a, b| a.total_cmp(b));
        median_f64(&intervals).map(|v| (v * 10.0).round() / 10.0)
    } else {
        None
    };

    let growth_velocity_score = match subscriber_count {
        Some(subs) if subs > 0 => {
            let mut recent_views: Vec<f64> = videos
                .iter()
                .take(5)
                .map(|(_, views)| (*views).max(0) as f64)
                .collect();
            recent_views.sort_by(|a, b| a.total_cmp(b));
            let med_views = median_f64(&recent_views).unwrap_or(0.0);
            ((med_views / (subs as f64)) * 100.0).round() / 100.0
        }
        _ => 0.0,
    };

    let freshness_status = match reference_tier {
        "local_leaders" => {
            let target = cadence_target_days.unwrap_or(21) as f64;
            let stale = (target * 2.2).max(45.0);
            if days_since_last > stale {
                "stale"
            } else if days_since_last <= target
                && median_upload_interval_days.is_none_or(|m| m <= target)
            {
                "fresh"
            } else {
                "slow"
            }
        }
        "rising_challengers" => {
            let target = cadence_target_days.unwrap_or(14) as f64;
            let stale = 45.0;
            if days_since_last > stale {
                "stale"
            } else if days_since_last <= 30.0
                && median_upload_interval_days.is_none_or(|m| m <= target)
            {
                "fresh"
            } else {
                "slow"
            }
        }
        _ => {
            let target = cadence_target_days.unwrap_or(7) as f64;
            let fresh_last = (target * 2.0).max(14.0);
            let stale = (target * 5.0).max(35.0);
            if days_since_last > stale {
                "stale"
            } else if days_since_last <= fresh_last
                && median_upload_interval_days.is_none_or(|m| m <= target)
            {
                "fresh"
            } else {
                "slow"
            }
        }
    }
    .to_owned();

    CreatorTelemetry {
        last_upload_at_ms: Some(last_upload_at_ms),
        median_upload_interval_days,
        uploads_last_30d,
        uploads_last_90d,
        freshness_status,
        growth_velocity_score,
    }
}

pub fn build_health_report(
    account_id: &str,
    channel_id: &str,
    channel_name: &str,
    niche_topic: &str,
    creators: &[CreatorRecord],
    now_ms: i64,
) -> RadarHealthReport {
    let mut tiers = Vec::with_capacity(REFERENCE_TIERS.len());
    let mut stale_creators = Vec::new();
    let mut slow_us_vanguard_creators = Vec::new();
    let mut fresh_count = 0usize;
    let mut slow_count = 0usize;
    let mut stale_count = 0usize;
    let mut unknown_count = 0usize;

    for creator in creators {
        match creator.freshness_status.as_str() {
            "fresh" => fresh_count += 1,
            "slow" => slow_count += 1,
            "stale" => stale_count += 1,
            _ => unknown_count += 1,
        }
        let days_since_last_upload = creator
            .last_upload_at_ms
            .map(|ts| (((now_ms - ts).max(0) as f64) / MS_PER_DAY * 10.0).round() / 10.0);

        if creator.freshness_status == "stale" {
            stale_creators.push(CreatorHealthAlert {
                creator_id: creator.creator_id.clone(),
                title: creator.title.clone(),
                reference_tier: creator.reference_tier.clone(),
                market_lang: creator.market_lang.clone(),
                days_since_last_upload,
                median_upload_interval_days: creator.median_upload_interval_days,
                freshness_status: creator.freshness_status.clone(),
                reason: "Aucune vidéo longue récente dans la fenêtre de fraîcheur du pôle."
                    .to_owned(),
            });
        } else if creator.reference_tier == "us_vanguard" && creator.freshness_status == "slow" {
            let target_days = creator.cadence_target_days.unwrap_or(7);
            let med_txt = creator
                .median_upload_interval_days
                .map(|m| format!("{m:.1} j"))
                .unwrap_or_else(|| "n/a".to_owned());
            slow_us_vanguard_creators.push(CreatorHealthAlert {
                creator_id: creator.creator_id.clone(),
                title: creator.title.clone(),
                reference_tier: creator.reference_tier.clone(),
                market_lang: creator.market_lang.clone(),
                days_since_last_upload,
                median_upload_interval_days: creator.median_upload_interval_days,
                freshness_status: creator.freshness_status.clone(),
                reason: format!("Cadence médiane {med_txt} supérieure à la cible <= {target_days} j."),
            });
        }
    }

    let mut active_local = 0usize;
    let mut active_us = 0usize;
    let mut active_rising = 0usize;

    for tier in REFERENCE_TIERS {
        let mut total = 0usize;
        let mut fresh = 0usize;
        let mut slow = 0usize;
        let mut stale = 0usize;
        let mut unknown = 0usize;
        for creator in creators.iter().filter(|c| c.reference_tier == tier) {
            total += 1;
            match creator.freshness_status.as_str() {
                "fresh" => fresh += 1,
                "slow" => slow += 1,
                "stale" => stale += 1,
                _ => unknown += 1,
            }
        }
        let non_stale = fresh + slow;
        match tier {
            "local_leaders" => active_local = non_stale,
            "us_vanguard" => active_us = non_stale,
            "rising_challengers" => active_rising = non_stale,
            _ => {}
        }
        let target_min = target_min_for_tier(tier);
        tiers.push(TierHealthSummary {
            tier: tier.to_owned(),
            target_min,
            total,
            fresh,
            slow,
            stale,
            unknown,
            default_cadence_days: default_cadence_for_tier(tier),
            meets_target: non_stale >= target_min,
        });
    }

    let ready_for_tri_tier_synthesis =
        active_local >= 1 && active_us >= 2 && active_rising >= 1 && (active_local + active_us + active_rising) >= 4;

    let mut recommendations = Vec::new();
    if active_local < 1 {
        recommendations.push(
            "Ajouter au moins 1 chaîne active dans `local_leaders` (ex. FR) pour calibrer le ton local."
                .to_owned(),
        );
    }
    if active_us < 2 {
        recommendations.push(
            "Ajouter au moins 2 chaînes actives dans `us_vanguard` (cadence <= 7 j) pour la référence qualité/rythme."
                .to_owned(),
        );
    }
    if active_rising < 1 {
        recommendations.push(
            "Ajouter au moins 1 chaîne active dans `rising_challengers` pour capter les signaux émergents."
                .to_owned(),
        );
    }
    if !stale_creators.is_empty() {
        recommendations.push(format!(
            "{} chaîne(s) dormante(s) (`stale`) détectée(s) : envisager leur remplacement ou rafraîchissement.",
            stale_creators.len()
        ));
    }
    if !slow_us_vanguard_creators.is_empty() {
        recommendations.push(format!(
            "{} chaîne(s) `us_vanguard` en cadence lente (`slow`) par rapport à la cible <= 7 j.",
            slow_us_vanguard_creators.len()
        ));
    }

    RadarHealthReport {
        account_id: account_id.to_owned(),
        channel_id: channel_id.to_owned(),
        channel_name: channel_name.to_owned(),
        niche_topic: niche_topic.to_owned(),
        evaluated_at_ms: now_ms,
        total_creators: creators.len(),
        fresh_count,
        slow_count,
        stale_count,
        unknown_count,
        tiers,
        stale_creators,
        slow_us_vanguard_creators,
        ready_for_tri_tier_synthesis,
        recommendations,
    }
}
