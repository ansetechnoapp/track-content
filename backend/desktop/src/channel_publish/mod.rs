//! Publication hybride YouTube (Lot 3B) :
//! - Upload natif via YouTube Data API v3 (`videos.insert` résumable, `thumbnails.set`, `captions.insert`)
//!   strictement isolé de `channel_analytics` (`youtube-channel-upload-oauth:{channel_id}`).
//! - Forçage `status.privacyStatus = "private"` par défaut (protection post-novembre 2026)
//!   et garde humaine obligatoire avant toute mise en ligne `public`.
//! - Pont 1-clic vers YouTube Studio (`studio.youtube.com/video/<id>/edit`) dans la session CEF
//!   de la chaîne pour les réglages hors API (monétisation, écrans de fin, fiches, A/B miniatures).

pub mod oauth;
pub mod youtube_upload;

use crate::channel_analytics::{AnalyticsError, ChannelScope};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const MAX_TITLE_CHARS: usize = 100;
pub const MAX_DESCRIPTION_CHARS: usize = 5_000;
pub const MAX_TAGS_COUNT: usize = 30;
pub const MAX_THUMBNAIL_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_CAPTIONS_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PublishPrivacyStatus {
    Private,
    Unlisted,
    Public,
}

impl PublishPrivacyStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Private => "private",
            Self::Unlisted => "unlisted",
            Self::Public => "public",
        }
    }

    pub fn parse(raw: &str) -> PublishResult<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "" | "private" => Ok(Self::Private),
            "unlisted" => Ok(Self::Unlisted),
            "public" => Ok(Self::Public),
            other => Err(PublishError::invalid(format!(
                "privacyStatus invalide : '{other}' (attendu : private, unlisted, public)."
            ))),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishStatusSummary {
    pub account_id: String,
    pub channel_id: String,
    pub channel_name: String,
    pub platform: String,
    pub external_channel_id: Option<String>,
    pub cef_session_id: Option<String>,
    pub upload_oauth_connected: bool,
    pub analytics_oauth_connected: bool,
    pub studio_home_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioBridgeTarget {
    pub channel_id: String,
    pub external_video_id: String,
    pub studio_edit_url: String,
    pub watch_url: String,
    pub cef_session_id: Option<String>,
    pub manual_checklist: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YouTubeUploadReport {
    pub channel_id: String,
    pub external_video_id: String,
    pub watch_url: String,
    pub studio_edit_url: String,
    pub cef_session_id: Option<String>,
    pub effective_privacy_status: String,
    pub publish_at: Option<String>,
    pub contains_synthetic_media: bool,
    pub thumbnail_uploaded: bool,
    pub captions_uploaded: bool,
    pub linked_item_id: Option<String>,
    pub linked_item_status: Option<String>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct YouTubeUploadRequest {
    pub channel_id: Option<String>,
    pub item_id: Option<String>,
    pub video_path: String,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub category_id: Option<String>,
    pub default_language: Option<String>,
    pub privacy_status: Option<String>,
    pub publish_at: Option<String>,
    pub contains_synthetic_media: bool,
    pub self_declared_made_for_kids: bool,
    pub thumbnail_path: Option<String>,
    pub captions_srt_path: Option<String>,
    pub captions_language: Option<String>,
    pub captions_name: Option<String>,
    pub human_authorization: Option<String>,
}

#[derive(Clone, Debug)]
pub struct PublishError {
    pub code: &'static str,
    pub message: String,
}

impl PublishError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new("invalid_request", message)
    }
}

impl std::fmt::Display for PublishError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl From<AnalyticsError> for PublishError {
    fn from(error: AnalyticsError) -> Self {
        Self::new(error.code, error.message)
    }
}

pub type PublishResult<T> = Result<T, PublishError>;

pub fn youtube_studio_edit_url(video_id: &str) -> PublishResult<String> {
    let clean = validate_youtube_video_id(video_id)?;
    Ok(format!("https://studio.youtube.com/video/{clean}/edit"))
}

pub fn youtube_watch_url(video_id: &str) -> PublishResult<String> {
    let clean = validate_youtube_video_id(video_id)?;
    Ok(format!("https://www.youtube.com/watch?v={clean}"))
}

pub fn validate_youtube_video_id(raw: &str) -> PublishResult<String> {
    let clean = raw.trim();
    if clean.len() < 6
        || clean.len() > 32
        || !clean
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    {
        return Err(PublishError::invalid(format!(
            "Identifiant vidéo YouTube invalide : '{clean}'."
        )));
    }
    Ok(clean.to_owned())
}

pub fn channel_cef_session_id(scope: &ChannelScope) -> Option<String> {
    let serialized = serde_json::to_value(&scope.channel).ok()?;
    serialized
        .get("cefSessionId")
        .or_else(|| serialized.get("cef_session_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

pub fn status_summary(channel_id: Option<&str>) -> PublishResult<PublishStatusSummary> {
    let scope = ChannelScope::load(channel_id)?;
    let cid = scope.channel.channel_id.clone();
    let studio_home_url = match scope.channel.external_channel_id.as_deref() {
        Some(ext) if !ext.trim().is_empty() => {
            format!("https://studio.youtube.com/channel/{}", ext.trim())
        }
        _ => "https://studio.youtube.com/".to_owned(),
    };
    Ok(PublishStatusSummary {
        account_id: scope.account_id.clone(),
        channel_id: cid.clone(),
        channel_name: scope.channel.name.clone(),
        platform: scope.channel.platform.clone(),
        external_channel_id: scope.channel.external_channel_id.clone(),
        cef_session_id: channel_cef_session_id(&scope),
        upload_oauth_connected: oauth::has_upload_oauth_tokens(&cid),
        analytics_oauth_connected: crate::channel_analytics::youtube_oauth::has_channel_oauth_tokens(&cid),
        studio_home_url,
    })
}

pub fn studio_bridge_target(
    channel_id: Option<&str>,
    video_id: &str,
) -> PublishResult<StudioBridgeTarget> {
    let scope = ChannelScope::load(channel_id)?;
    let clean_id = validate_youtube_video_id(video_id)?;
    Ok(StudioBridgeTarget {
        channel_id: scope.channel.channel_id.clone(),
        studio_edit_url: youtube_studio_edit_url(&clean_id)?,
        watch_url: youtube_watch_url(&clean_id)?,
        external_video_id: clean_id,
        cef_session_id: channel_cef_session_id(&scope),
        manual_checklist: vec![
            "Activer la monétisation AdSense et vérifier les coupures mid-roll.".to_owned(),
            "Configurer écrans de fin, fiches et test A/B miniatures si disponible.".to_owned(),
            "Valider la déclaration contenu modifié/synthétique et planifier ou publier.".to_owned(),
        ],
    })
}

/// Construit le corps JSON `snippet` + `status` pour `videos.insert` en garantissant
/// que `status.privacyStatus` est TOUJOURS explicite (jamais omis) et vaut `"private"`
/// par défaut ou lorsqu'une date `publishAt` est programmée.
pub fn build_youtube_insert_metadata(req: &YouTubeUploadRequest) -> PublishResult<(Value, PublishPrivacyStatus, Option<String>)> {
    let title = req.title.trim();
    if title.is_empty() || title.chars().count() > MAX_TITLE_CHARS {
        return Err(PublishError::invalid(format!(
            "title doit compter entre 1 et {MAX_TITLE_CHARS} caractères."
        )));
    }
    let description = req.description.trim();
    if description.chars().count() > MAX_DESCRIPTION_CHARS {
        return Err(PublishError::invalid(format!(
            "description ne peut dépasser {MAX_DESCRIPTION_CHARS} caractères."
        )));
    }
    let requested_privacy = PublishPrivacyStatus::parse(req.privacy_status.as_deref().unwrap_or("private"))?;
    let publish_at = req
        .publish_at
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    if let Some(ref iso) = publish_at {
        validate_publish_at_iso(iso)?;
    }

    let auth_ok = req
        .human_authorization
        .as_deref()
        .map(str::trim)
        .is_some_and(|s| s.chars().count() >= 4);

    if requested_privacy == PublishPrivacyStatus::Public && !auth_ok {
        return Err(PublishError::new(
            "human_authorization_required",
            "Une publication directe en mode `public` exige une autorisation humaine explicite (`humanAuthorization`). Par défaut, uploadez en `private` puis validez dans YouTube Studio.",
        ));
    }

    // Règle YouTube API v3 : `publishAt` impose `privacyStatus = "private"`.
    let effective_privacy = if publish_at.is_some() {
        PublishPrivacyStatus::Private
    } else {
        requested_privacy
    };

    let tags: Vec<String> = req
        .tags
        .iter()
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
        .take(MAX_TAGS_COUNT)
        .collect();
    let category_id = req
        .category_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
        .unwrap_or("27");

    let mut snippet = json!({
        "title": title,
        "description": description,
        "categoryId": category_id,
    });
    if !tags.is_empty() {
        snippet["tags"] = json!(tags);
    }
    if let Some(lang) = req
        .default_language
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        snippet["defaultLanguage"] = json!(lang);
        snippet["defaultAudioLanguage"] = json!(lang);
    }

    let mut status = json!({
        "privacyStatus": effective_privacy.as_str(),
        "selfDeclaredMadeForKids": req.self_declared_made_for_kids,
        "containsSyntheticMedia": req.contains_synthetic_media,
    });
    if let Some(ref iso) = publish_at {
        status["publishAt"] = json!(iso);
    }

    Ok((
        json!({
            "snippet": snippet,
            "status": status,
        }),
        effective_privacy,
        publish_at,
    ))
}

fn validate_publish_at_iso(raw: &str) -> PublishResult<()> {
    let valid_len = (20..=35).contains(&raw.len());
    let has_t = raw.contains('T');
    let has_tz = raw.ends_with('Z') || raw.contains('+') || raw[10..].contains('-');
    if !valid_len || !has_t || !has_tz {
        return Err(PublishError::invalid(
            "publishAt doit être au format RFC3339 / ISO-8601 avec fuseau (ex: 2027-01-15T18:00:00Z).",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_req() -> YouTubeUploadRequest {
        YouTubeUploadRequest {
            video_path: "C:/tmp/export.mp4".to_owned(),
            title: "Comment ASML domine la lithographie EUV".to_owned(),
            description: "Enquête documentaire complète.".to_owned(),
            tags: vec!["asml".to_owned(), "tech".to_owned()],
            contains_synthetic_media: true,
            ..Default::default()
        }
    }

    #[test]
    fn default_metadata_forces_explicit_private_and_blocks_unauthorized_public() {
        let (meta, privacy, publish_at) = build_youtube_insert_metadata(&base_req()).unwrap();
        assert_eq!(privacy, PublishPrivacyStatus::Private);
        assert_eq!(publish_at, None);
        assert_eq!(meta["status"]["privacyStatus"], "private");
        assert_eq!(meta["status"]["selfDeclaredMadeForKids"], false);
        assert_eq!(meta["status"]["containsSyntheticMedia"], true);

        let mut pub_req = base_req();
        pub_req.privacy_status = Some("public".to_owned());
        assert_eq!(
            build_youtube_insert_metadata(&pub_req).unwrap_err().code,
            "human_authorization_required"
        );

        pub_req.human_authorization = Some("Validé par l'humain".to_owned());
        let (pub_meta, pub_priv, _) = build_youtube_insert_metadata(&pub_req).unwrap();
        assert_eq!(pub_priv, PublishPrivacyStatus::Public);
        assert_eq!(pub_meta["status"]["privacyStatus"], "public");
    }

    #[test]
    fn scheduled_publish_at_forces_private_per_youtube_api_contract() {
        let mut req = base_req();
        req.privacy_status = Some("public".to_owned());
        req.human_authorization = Some("Validé".to_owned());
        req.publish_at = Some("2027-01-20T17:00:00Z".to_owned());
        let (meta, privacy, publish_at) = build_youtube_insert_metadata(&req).unwrap();
        assert_eq!(privacy, PublishPrivacyStatus::Private);
        assert_eq!(publish_at.as_deref(), Some("2027-01-20T17:00:00Z"));
        assert_eq!(meta["status"]["privacyStatus"], "private");
        assert_eq!(meta["status"]["publishAt"], "2027-01-20T17:00:00Z");
    }

    #[test]
    fn studio_edit_url_validates_video_id() {
        assert_eq!(
            youtube_studio_edit_url("dQw4w9WgXcQ").unwrap(),
            "https://studio.youtube.com/video/dQw4w9WgXcQ/edit"
        );
        assert!(youtube_studio_edit_url("../bad").is_err());
    }
}
