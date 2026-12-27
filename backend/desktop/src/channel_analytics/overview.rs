//! Lectures destinées à l’interface et aux agents : pouls compact et audience d’une chaîne.

use super::{
    AnalyticsPlatform, AnalyticsPulseSummary, AnalyticsResult, ChannelAnalyticsSnapshot,
    ChannelScope,
    store::ChannelAnalyticsStore,
    workspace,
    youtube_oauth::{ChannelOAuthState, has_channel_oauth_tokens},
    youtube_reporting::REACH_BASIC_REPORT_TYPE,
};
use serde::Serialize;

const OVERVIEW_VIDEOS: usize = 50;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelOverview {
    pub channel_id: String,
    pub platform: AnalyticsPlatform,
    pub auth_state: &'static str,
    pub external_handle: Option<String>,
    pub snapshot: Option<ChannelAnalyticsSnapshot>,
    /// Dernière lecture des impressions ; `None` tant que le suivi n’a jamais été lancé.
    pub reach_synced_at_ms: Option<i64>,
    pub videos: Vec<OverviewVideo>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewVideo {
    pub external_video_id: String,
    pub title: String,
    pub published_at_ms: Option<i64>,
    pub duration_sec: Option<f64>,
    pub views: Option<u64>,
    pub has_retention_curve: bool,
}

/// Index L1 en SQLite pur : ni Gestionnaire d’identification, ni navigateur, ni réseau.
pub fn pulse(reference: Option<&str>) -> AnalyticsResult<AnalyticsPulseSummary> {
    let summary = workspace()?;
    let wanted = reference
        .map(|reference| ChannelScope::select(&summary, Some(reference)))
        .transpose()?;
    let active_pulse_id = summary
        .active_channel
        .parent_channels
        .iter()
        .find(|parent| parent.is_primary)
        .or_else(|| summary.active_channel.parent_channels.first())
        .map(|parent| parent.channel_id.as_str())
        .unwrap_or(summary.active_channel.channel_id.as_str());
    let has_real_linked_channels = summary
        .channels
        .iter()
        .any(|channel| !channel.archived && !channel.linked_niches.is_empty());
    let channels: Vec<_> = summary
        .channels
        .iter()
        .filter(|channel| match &wanted {
            Some(scope) => scope.channel.channel_id == channel.channel_id,
            None => {
                if channel.archived || !channel.parent_channels.is_empty() {
                    return false;
                }
                if has_real_linked_channels
                    && channel.is_default
                    && channel.linked_niches.is_empty()
                    && channel.cef_session_id.is_none()
                    && channel.external_channel_id.is_none()
                    && channel.channel_id != active_pulse_id
                {
                    return false;
                }
                true
            }
        })
        .collect();
    ChannelAnalyticsStore::open()?.build_compact_pulse(
        &summary.active_account.account_id,
        Some(active_pulse_id),
        &channels,
    )
}

pub fn channel(scope: &ChannelScope) -> AnalyticsResult<ChannelOverview> {
    let store = ChannelAnalyticsStore::open()?;
    let channel_id = scope.channel.channel_id.as_str();
    let auth_state = match scope.platform {
        AnalyticsPlatform::Tiktok => "csv",
        AnalyticsPlatform::Youtube => {
            connection_state(store.auth_state(channel_id)?, has_channel_oauth_tokens(channel_id)).as_str()
        }
    };
    Ok(ChannelOverview {
        channel_id: channel_id.to_owned(),
        platform: scope.platform,
        auth_state,
        external_handle: scope.channel.external_handle.clone(),
        snapshot: store.latest_channel_snapshot(&scope.account_id, channel_id, scope.platform)?,
        reach_synced_at_ms: store
            .get_reporting_job(channel_id, REACH_BASIC_REPORT_TYPE)?
            .and_then(|job| job.last_synced_at_ms),
        videos: store
            .list_video_snapshots(&scope.account_id, channel_id, OVERVIEW_VIDEOS)?
            .into_iter()
            .filter(|video| video.platform == scope.platform)
            .map(|video| OverviewVideo {
                duration_sec: video.published_duration_us.map(|duration| duration as f64 / 1_000_000.0),
                has_retention_curve: !video.retention_curve.is_empty(),
                external_video_id: video.external_video_id,
                title: video.title,
                published_at_ms: video.published_at_ms,
                views: video.views,
            })
            .collect(),
    })
}

/// Le jeton vit dans Windows : sans lui, l’état enregistré ne vaut plus rien.
fn connection_state(recorded: ChannelOAuthState, has_token: bool) -> ChannelOAuthState {
    match (has_token, recorded) {
        (false, _) => ChannelOAuthState::NotConnected,
        (true, ChannelOAuthState::ReauthRequired) => ChannelOAuthState::ReauthRequired,
        (true, _) => ChannelOAuthState::Connected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recorded_state_never_hides_a_missing_token() {
        use ChannelOAuthState::*;
        assert_eq!(connection_state(Connected, false), NotConnected);
        assert_eq!(connection_state(ReauthRequired, false), NotConnected);
        assert_eq!(connection_state(ReauthRequired, true), ReauthRequired);
        assert_eq!(connection_state(NotConnected, true), Connected);
    }
}
