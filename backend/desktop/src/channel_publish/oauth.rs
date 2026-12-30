//! OAuth YouTube Upload isolé par chaîne (`youtube-channel-upload-oauth:{channel_id}`).
//!
//! Strictement séparé du jeton lecture seule `youtube-channel-oauth:{channel_id}` de
//! `channel_analytics/youtube_oauth.rs` afin de ne jamais révoquer ni élargir les scopes
//! Analytics existants.

use super::{PublishError, PublishResult};
use crate::channel_analytics::{
    AnalyticsPlatform, ChannelScope,
    google_api::GoogleApi,
    youtube_oauth::{
        YOUTUBE_CHANNELS_MINE_URL, VerifiedYouTubeChannelIdentity, parse_mine_channel_identity,
    },
};
use crate::connections_hub::oauth_flows::{
    PKCE_LOOPBACK_TIMEOUT_SECS, bind_loopback_listener, http_client,
};
use crate::google_drive::{
    self,
    oauth::{
        GOOGLE_AUTH_ENDPOINT, GOOGLE_TOKEN_ENDPOINT, OAuthTokenSet,
        build_pkce_authorize_url_for_scope, current_unix_ms, exchange_authorization_code,
        generate_pkce_pair, refresh_access_token, wait_for_oauth_callback,
    },
};
use crate::storage::Database;
use crate::workspace_hub::store::WorkspaceHubStore;
use std::net::TcpListener;
use url::Url;

const KEYRING_SERVICE: &str = "TrackContentDesktop";
const UPLOAD_CORE_SCOPE: &str = "https://www.googleapis.com/auth/youtube.upload";
pub const YOUTUBE_UPLOAD_SCOPES: &str =
    "https://www.googleapis.com/auth/youtube.upload https://www.googleapis.com/auth/youtube.force-ssl https://www.googleapis.com/auth/youtube.readonly";
const TOKEN_MARGIN_MS: i64 = 120_000;

pub fn upload_oauth_entry_name(channel_id: &str) -> String {
    format!("youtube-channel-upload-oauth:{}", channel_id.trim())
}

pub fn build_upload_oauth_authorize_url(
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    code_challenge: &str,
) -> PublishResult<String> {
    build_pkce_authorize_url_for_scope(
        GOOGLE_AUTH_ENDPOINT,
        client_id,
        redirect_uri,
        YOUTUBE_UPLOAD_SCOPES,
        state,
        code_challenge,
        &[("access_type", "offline"), ("prompt", "consent")],
    )
    .map_err(oauth_error)
}

struct GoogleClient {
    id: String,
    secret: Option<String>,
}

impl GoogleClient {
    fn load() -> PublishResult<Self> {
        let id = Database::open()
            .and_then(|database| google_drive::load_config(&database))
            .map_err(oauth_error)?
            .api_v3_client_id
            .trim()
            .to_owned();
        if id.is_empty() {
            return Err(PublishError::new(
                "google_client_missing",
                "Importe d’abord client_secret_*.json dans Connexions → Google Drive.",
            ));
        }
        let secret = google_drive::oauth::load_client_secret().map_err(oauth_error)?;
        Ok(Self { id, secret })
    }
}

pub struct UploadOAuthAttempt {
    pub authorize_url: String,
    client: GoogleClient,
    listener: TcpListener,
    redirect_uri: String,
    state: String,
    verifier: String,
}

impl UploadOAuthAttempt {
    pub fn begin(scope: &ChannelScope) -> PublishResult<Self> {
        scope.ensure_unlocked()?;
        scope.require(AnalyticsPlatform::Youtube)?;
        let client = GoogleClient::load()?;
        let (listener, redirect_uri) = bind_loopback_listener().map_err(oauth_error)?;
        let state = uuid::Uuid::new_v4().simple().to_string();
        let (verifier, challenge) = generate_pkce_pair();
        Ok(Self {
            authorize_url: build_upload_oauth_authorize_url(
                &client.id,
                &redirect_uri,
                &state,
                &challenge,
            )?,
            client,
            listener,
            redirect_uri,
            state,
            verifier,
        })
    }

    pub fn finish(self, channel_id: &str) -> PublishResult<VerifiedYouTubeChannelIdentity> {
        let code = wait_for_oauth_callback(&self.listener, &self.state, PKCE_LOOPBACK_TIMEOUT_SECS)
            .map_err(oauth_error)?;
        let tokens = exchange_authorization_code(
            &http_client().map_err(oauth_error)?,
            GOOGLE_TOKEN_ENDPOINT,
            &self.client.id,
            self.client.secret.as_deref(),
            &code,
            &self.verifier,
            &self.redirect_uri,
        )
        .map_err(oauth_error)?;
        ensure_upload_scope(&tokens.scope)?;

        let mine = Url::parse(YOUTUBE_CHANNELS_MINE_URL)
            .map_err(|error| PublishError::new("invalid_url", error.to_string()))?;
        let identity = parse_mine_channel_identity(
            &GoogleApi::new("YouTube Data API v3")?.get(&mine, &tokens.access_token)?,
        )?;

        let hub = WorkspaceHubStore::open()
            .map_err(|err| PublishError::new(err.code, err.message))?;
        let summary = hub
            .bootstrap_summary()
            .map_err(|err| PublishError::new(err.code, err.message))?;
        let scope = ChannelScope::select(&summary, Some(channel_id))?;
        if let Some(linked) = scope.channel.external_channel_id.as_deref()
            && linked != identity.external_channel_id
        {
            return Err(PublishError::new(
                "youtube_channel_mismatch",
                format!(
                    "Ce compte Google ouvre « {} » ({}), alors que « {} » est reliée à {linked}.",
                    identity.title, identity.external_channel_id, scope.channel.name
                ),
            ));
        }

        save_upload_oauth_tokens(&scope.channel.channel_id, &tokens)?;
        Ok(identity)
    }
}

pub fn ensure_upload_scope(granted: &str) -> PublishResult<()> {
    if granted
        .split_whitespace()
        .any(|scope| scope == UPLOAD_CORE_SCOPE)
    {
        return Ok(());
    }
    Err(PublishError::new(
        "upload_scope_refused",
        "Google n’a pas accordé la permission youtube.upload. Recommence en laissant la case cochée.",
    ))
}

pub fn access_token(channel_id: &str) -> PublishResult<String> {
    let Some(current) = load_upload_oauth_tokens(channel_id)? else {
        return Err(PublishError::new(
            "upload_not_connected",
            "Connecte d’abord l’accès YouTube Upload de cette chaîne (`channel-publish oauth-start`).",
        ));
    };
    if !current.access_token.is_empty()
        && current.expires_at_ms > current_unix_ms() + TOKEN_MARGIN_MS
    {
        return Ok(current.access_token);
    }
    if current
        .refresh_token
        .as_deref()
        .is_none_or(|token| token.trim().is_empty())
    {
        return Err(PublishError::new(
            "upload_reauth_required",
            "Le jeton YouTube Upload a expiré : reconnecte l’accès Upload de cette chaîne.",
        ));
    }
    let client = GoogleClient::load()?;
    let refreshed = refresh_access_token(
        &http_client().map_err(oauth_error)?,
        GOOGLE_TOKEN_ENDPOINT,
        &client.id,
        client.secret.as_deref(),
        &current,
    )
    .map_err(|error| {
        if error.contains("invalid_grant") {
            PublishError::new(
                "upload_reauth_required",
                "Le jeton YouTube Upload a expiré (mode Testing 7 j) : reconnecte la chaîne.",
            )
        } else {
            oauth_error(error)
        }
    })?;
    save_upload_oauth_tokens(channel_id, &refreshed)?;
    Ok(refreshed.access_token)
}

pub fn disconnect(scope: &ChannelScope) -> PublishResult<()> {
    scope.ensure_unlocked()?;
    delete_upload_oauth_tokens(&scope.channel.channel_id)
}

fn oauth_error(error: String) -> PublishError {
    PublishError::new("oauth_error", error)
}

#[cfg(windows)]
fn keyring_entry(channel_id: &str) -> PublishResult<keyring::Entry> {
    let trimmed = channel_id.trim();
    if trimmed.is_empty() {
        return Err(PublishError::invalid("Identifiant de chaîne vide."));
    }
    keyring::Entry::new(KEYRING_SERVICE, &upload_oauth_entry_name(trimmed)).map_err(|error| {
        PublishError::new(
            "keyring_error",
            format!("Gestionnaire d'identifiants Windows indisponible : {error}"),
        )
    })
}

#[cfg(windows)]
pub fn load_upload_oauth_tokens(channel_id: &str) -> PublishResult<Option<OAuthTokenSet>> {
    match keyring_entry(channel_id)?.get_password() {
        Ok(raw) if !raw.trim().is_empty() => {
            let parsed: OAuthTokenSet = serde_json::from_str(&raw).map_err(|error| {
                PublishError::new(
                    "invalid_oauth_payload",
                    format!("Jeton OAuth YouTube Upload corrompu : {error}"),
                )
            })?;
            Ok(Some(parsed))
        }
        Ok(_) | Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(PublishError::new(
            "keyring_error",
            format!("Lecture du jeton YouTube Upload impossible : {error}"),
        )),
    }
}

#[cfg(not(windows))]
pub fn load_upload_oauth_tokens(_channel_id: &str) -> PublishResult<Option<OAuthTokenSet>> {
    Ok(None)
}

#[cfg(windows)]
pub fn save_upload_oauth_tokens(channel_id: &str, tokens: &OAuthTokenSet) -> PublishResult<()> {
    let raw = serde_json::to_string(tokens).map_err(|error| {
        PublishError::new(
            "serialization_error",
            format!("Sérialisation OAuth Upload impossible : {error}"),
        )
    })?;
    keyring_entry(channel_id)?
        .set_password(&raw)
        .map_err(|error| {
            PublishError::new(
                "keyring_error",
                format!("Enregistrement du jeton YouTube Upload impossible : {error}"),
            )
        })
}

#[cfg(not(windows))]
pub fn save_upload_oauth_tokens(_channel_id: &str, _tokens: &OAuthTokenSet) -> PublishResult<()> {
    Err(PublishError::new(
        "keyring_error",
        "Le stockage Keyring requiert Windows.",
    ))
}

#[cfg(windows)]
pub fn delete_upload_oauth_tokens(channel_id: &str) -> PublishResult<()> {
    match keyring_entry(channel_id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(PublishError::new(
            "keyring_error",
            format!("Suppression du jeton YouTube Upload impossible : {error}"),
        )),
    }
}

#[cfg(not(windows))]
pub fn delete_upload_oauth_tokens(_channel_id: &str) -> PublishResult<()> {
    Ok(())
}

pub fn has_upload_oauth_tokens(channel_id: &str) -> bool {
    matches!(load_upload_oauth_tokens(channel_id), Ok(Some(_)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::channel_analytics::youtube_oauth::{
        YOUTUBE_ANALYTICS_SCOPES, channel_oauth_entry_name,
    };

    #[test]
    fn upload_oauth_is_strictly_isolated_from_analytics_oauth() {
        assert_ne!(
            upload_oauth_entry_name("ch_1"),
            channel_oauth_entry_name("ch_1")
        );
        assert!(YOUTUBE_ANALYTICS_SCOPES.split(' ').all(|s| s.ends_with(".readonly")));
        assert!(ensure_upload_scope(YOUTUBE_UPLOAD_SCOPES).is_ok());
        assert_eq!(
            ensure_upload_scope(YOUTUBE_ANALYTICS_SCOPES).unwrap_err().code,
            "upload_scope_refused"
        );
    }
}
