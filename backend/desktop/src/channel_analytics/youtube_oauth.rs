//! OAuth YouTube isolé par chaîne (`youtube-channel-oauth:{channel_id}`).
//!
//! Laisse strictement intact le jeton global `youtube-oauth:{account_id}` de
//! `creators_radar/keyring_store.rs` (Lot FREE-4). Gère la vérification
//! `channels.list?part=snippet&mine=true` (Brand Accounts) et la détection
//! non destructive de l'expiration 7 jours du mode Google OAuth *Testing*.

use super::{
    AnalyticsError, AnalyticsPlatform, AnalyticsResult, ChannelScope,
    google_api::{GoogleApi, reauth_required},
    store::ChannelAnalyticsStore,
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
use crate::workspace_hub::{ChannelRecord, store::WorkspaceHubStore};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::net::TcpListener;
use url::Url;

const KEYRING_SERVICE: &str = "TrackContentDesktop";
const ANALYTICS_SCOPE: &str = "https://www.googleapis.com/auth/yt-analytics.readonly";
/// La même autorisation couvre Analytics v2 et Reporting v1.
pub const YOUTUBE_ANALYTICS_SCOPES: &str =
    "https://www.googleapis.com/auth/youtube.readonly https://www.googleapis.com/auth/yt-analytics.readonly";
/// Marge avant l’expiration d’un jeton, pour qu’il serve encore pendant la synchronisation.
const TOKEN_MARGIN_MS: i64 = 120_000;
pub const YOUTUBE_CHANNELS_MINE_URL: &str =
    "https://www.googleapis.com/youtube/v3/channels?part=snippet&mine=true";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelOAuthState {
    NotConnected,
    Connected,
    ReauthRequired,
}

impl ChannelOAuthState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotConnected => "not_connected",
            Self::Connected => "connected",
            Self::ReauthRequired => "reauth_required",
        }
    }

    pub fn parse(raw: &str) -> Self {
        [Self::Connected, Self::ReauthRequired]
            .into_iter()
            .find(|state| state.as_str() == raw)
            .unwrap_or(Self::NotConnected)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifiedYouTubeChannelIdentity {
    pub external_channel_id: String,
    pub title: String,
    pub external_handle: Option<String>,
}

pub fn channel_oauth_entry_name(channel_id: &str) -> String {
    format!("youtube-channel-oauth:{}", channel_id.trim())
}

/// Construit l'URL d'autorisation PKCE permettant soit le navigateur système,
/// soit l'ouverture/copie directe dans la session CEF dédiée de cette chaîne.
pub fn build_channel_oauth_authorize_url(
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    code_challenge: &str,
) -> AnalyticsResult<String> {
    build_pkce_authorize_url_for_scope(
        GOOGLE_AUTH_ENDPOINT,
        client_id,
        redirect_uri,
        YOUTUBE_ANALYTICS_SCOPES,
        state,
        code_challenge,
        // Sans ces deux paramètres, Google ne rend pas de jeton de renouvellement.
        &[("access_type", "offline"), ("prompt", "consent")],
    )
    .map_err(oauth_error)
}

/// Client Google « Application de bureau », importé une fois avec la carte Google Drive.
struct GoogleClient {
    id: String,
    secret: Option<String>,
}

impl GoogleClient {
    fn load() -> AnalyticsResult<Self> {
        let id = Database::open()
            .and_then(|database| google_drive::load_config(&database))
            .map_err(oauth_error)?
            .api_v3_client_id
            .trim()
            .to_owned();
        if id.is_empty() {
            return Err(AnalyticsError::new(
                "google_client_missing",
                "Importe d’abord le fichier client_secret_*.json dans Connexions → Google Drive.",
            ));
        }
        let secret = google_drive::oauth::load_client_secret().map_err(oauth_error)?;
        Ok(Self { id, secret })
    }
}

/// Demande d’accord en cours : l’adresse est prête, Google n’a pas encore répondu.
pub struct ChannelOAuthAttempt {
    pub authorize_url: String,
    client: GoogleClient,
    listener: TcpListener,
    redirect_uri: String,
    state: String,
    verifier: String,
}

impl ChannelOAuthAttempt {
    pub fn begin(scope: &ChannelScope) -> AnalyticsResult<Self> {
        scope.ensure_unlocked()?;
        scope.require(AnalyticsPlatform::Youtube)?;
        let client = GoogleClient::load()?;
        let (listener, redirect_uri) = bind_loopback_listener().map_err(oauth_error)?;
        let state = uuid::Uuid::new_v4().simple().to_string();
        let (verifier, challenge) = generate_pkce_pair();
        Ok(Self {
            authorize_url: build_channel_oauth_authorize_url(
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

    /// Attend l’accord, vérifie la chaîne obtenue, puis relie le jeton à elle seule.
    pub fn finish(self, channel_id: &str) -> AnalyticsResult<VerifiedYouTubeChannelIdentity> {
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
        ensure_analytics_scope(&tokens.scope)?;
        let mine = Url::parse(YOUTUBE_CHANNELS_MINE_URL)
            .map_err(|error| AnalyticsError::new("invalid_url", error.to_string()))?;
        let identity = parse_mine_channel_identity(
            &GoogleApi::new("YouTube Data API v3")?.get(&mine, &tokens.access_token)?,
        )?;

        let hub_error = |error: crate::workspace_hub::HubError| {
            AnalyticsError::new(error.code, error.message)
        };
        let mut hub = WorkspaceHubStore::open().map_err(hub_error)?;
        let summary = hub.bootstrap_summary().map_err(hub_error)?;
        let scope = ChannelScope::select(&summary, Some(channel_id))?;
        ensure_identity_fits(&scope.channel, &summary.channels, &identity)?;
        let mut link = json!({ "externalChannelId": identity.external_channel_id });
        if let Some(handle) = &identity.external_handle {
            link["externalHandle"] = json!(handle);
        }
        hub.update_channel(channel_id, &link).map_err(hub_error)?;
        save_channel_oauth_tokens(channel_id, &tokens)?;
        ChannelAnalyticsStore::open()?.set_auth_state(
            &scope.account_id,
            channel_id,
            ChannelOAuthState::Connected,
        )?;
        Ok(identity)
    }
}

/// L’écran de Google permet de décocher une autorisation : le vérifier avant d’enregistrer.
fn ensure_analytics_scope(granted: &str) -> AnalyticsResult<()> {
    if granted.split_whitespace().any(|scope| scope == ANALYTICS_SCOPE) {
        return Ok(());
    }
    Err(AnalyticsError::new(
        "analytics_scope_refused",
        "Google n’a pas reçu l’accord pour lire les statistiques. Recommence en laissant cette case cochée.",
    ))
}

/// Une chaîne déjà reliée ne change jamais d’identité en silence.
fn ensure_identity_fits(
    channel: &ChannelRecord,
    channels: &[ChannelRecord],
    identity: &VerifiedYouTubeChannelIdentity,
) -> AnalyticsResult<()> {
    let received = identity.external_channel_id.as_str();
    if let Some(linked) = channel.external_channel_id.as_deref()
        && linked != received
    {
        return Err(AnalyticsError::new(
            "youtube_channel_mismatch",
            format!(
                "Ce compte Google ouvre « {} » ({received}), alors que « {} » est reliée à {linked}. Déconnecte-la d’abord pour changer de compte.",
                identity.title, channel.name
            ),
        ));
    }
    if let Some(other) = channels.iter().find(|other| {
        other.channel_id != channel.channel_id
            && other.external_channel_id.as_deref() == Some(received)
    }) {
        return Err(AnalyticsError::new(
            "youtube_channel_already_linked",
            format!("« {} » est déjà reliée à la chaîne « {} ».", identity.title, other.name),
        ));
    }
    Ok(())
}

/// Jeton d’accès valide pour cette chaîne, renouvelé si besoin.
pub fn access_token(channel_id: &str) -> AnalyticsResult<String> {
    let Some(current) = load_channel_oauth_tokens(channel_id)? else {
        return Err(AnalyticsError::new(
            "not_connected",
            "Connecte d’abord le compte YouTube de cette chaîne.",
        ));
    };
    if !current.access_token.is_empty()
        && current.expires_at_ms > current_unix_ms() + TOKEN_MARGIN_MS
    {
        return Ok(current.access_token);
    }
    if current.refresh_token.as_deref().is_none_or(|token| token.trim().is_empty()) {
        return Err(reauth_required());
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
            reauth_required()
        } else {
            oauth_error(error)
        }
    })?;
    save_channel_oauth_tokens(channel_id, &refreshed)?;
    Ok(refreshed.access_token)
}

/// Retire l’accès sans effacer les chiffres enregistrés ni le pseudo public.
pub fn disconnect(scope: &ChannelScope) -> AnalyticsResult<()> {
    scope.ensure_unlocked()?;
    let channel_id = &scope.channel.channel_id;
    WorkspaceHubStore::open()
        .and_then(|mut hub| hub.update_channel(channel_id, &json!({ "externalChannelId": null })))
        .map_err(|error| AnalyticsError::new(error.code, error.message))?;
    delete_channel_oauth_tokens(channel_id)?;
    ChannelAnalyticsStore::open()?.forget_connection(channel_id)
}

fn oauth_error(error: String) -> AnalyticsError {
    AnalyticsError::new("oauth_error", error)
}

/// Extrait l'identité vérifiée `UC...` + `@handle` retournée par `channels.list?part=snippet&mine=true`.
pub fn parse_mine_channel_identity(body: &str) -> AnalyticsResult<VerifiedYouTubeChannelIdentity> {
    let payload: Value = serde_json::from_str(body).map_err(|err| {
        AnalyticsError::new("invalid_json", format!("Réponse channels.list invalide : {err}"))
    })?;
    let Some(first) = payload
        .get("items")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
    else {
        return Err(AnalyticsError::new(
            "no_youtube_channel",
            "Aucune chaîne YouTube associée à ce compte Google / Brand Account.",
        ));
    };
    let external_channel_id = first
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| {
            AnalyticsError::new("missing_channel_id", "Identifiant de chaîne YouTube absent.")
        })?
        .to_owned();
    let snippet = first.get("snippet");
    let title = snippet
        .and_then(|s| s.get("title"))
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default()
        .to_owned();
    let external_handle = snippet
        .and_then(|s| s.get("customUrl"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .map(str::to_owned);

    Ok(VerifiedYouTubeChannelIdentity {
        external_channel_id,
        title,
        external_handle,
    })
}

#[cfg(windows)]
fn keyring_entry(channel_id: &str) -> AnalyticsResult<keyring::Entry> {
    let trimmed = channel_id.trim();
    if trimmed.is_empty() {
        return Err(AnalyticsError::new(
            "invalid_channel_id",
            "Identifiant de chaîne vide pour le Keyring YouTube.",
        ));
    }
    keyring::Entry::new(KEYRING_SERVICE, &channel_oauth_entry_name(trimmed)).map_err(|error| {
        AnalyticsError::new(
            "keyring_error",
            format!("Gestionnaire d'informations d'identification Windows indisponible : {error}"),
        )
    })
}

#[cfg(windows)]
pub fn load_channel_oauth_tokens(channel_id: &str) -> AnalyticsResult<Option<OAuthTokenSet>> {
    match keyring_entry(channel_id)?.get_password() {
        Ok(raw) if !raw.trim().is_empty() => {
            let parsed: OAuthTokenSet = serde_json::from_str(&raw).map_err(|error| {
                AnalyticsError::new(
                    "invalid_oauth_payload",
                    format!("Jeton OAuth YouTube corrompu pour {channel_id} : {error}"),
                )
            })?;
            Ok(Some(parsed))
        }
        Ok(_) | Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(AnalyticsError::new(
            "keyring_error",
            format!("Lecture du jeton OAuth YouTube impossible : {error}"),
        )),
    }
}

#[cfg(not(windows))]
pub fn load_channel_oauth_tokens(_channel_id: &str) -> AnalyticsResult<Option<OAuthTokenSet>> {
    Ok(None)
}

#[cfg(windows)]
pub fn save_channel_oauth_tokens(channel_id: &str, tokens: &OAuthTokenSet) -> AnalyticsResult<()> {
    let raw = serde_json::to_string(tokens).map_err(|error| {
        AnalyticsError::new(
            "serialization_error",
            format!("Sérialisation OAuth impossible : {error}"),
        )
    })?;
    keyring_entry(channel_id)?
        .set_password(&raw)
        .map_err(|error| {
            AnalyticsError::new(
                "keyring_error",
                format!("Enregistrement du jeton OAuth YouTube impossible : {error}"),
            )
        })
}

#[cfg(not(windows))]
pub fn save_channel_oauth_tokens(_channel_id: &str, _tokens: &OAuthTokenSet) -> AnalyticsResult<()> {
    Err(AnalyticsError::new(
        "keyring_error",
        "Le stockage Keyring par chaîne requiert Windows.",
    ))
}

#[cfg(windows)]
pub fn delete_channel_oauth_tokens(channel_id: &str) -> AnalyticsResult<()> {
    match keyring_entry(channel_id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(AnalyticsError::new(
            "keyring_error",
            format!("Suppression du jeton OAuth YouTube impossible : {error}"),
        )),
    }
}

#[cfg(not(windows))]
pub fn delete_channel_oauth_tokens(_channel_id: &str) -> AnalyticsResult<()> {
    Ok(())
}

pub fn has_channel_oauth_tokens(channel_id: &str) -> bool {
    matches!(load_channel_oauth_tokens(channel_id), Ok(Some(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(id: &str, external_id: Option<&str>) -> ChannelRecord {
        serde_json::from_value(json!({
            "channelId": id, "accountId": "acc", "slug": id, "name": format!("Chaîne {id}"),
            "nicheTopic": "", "language": "fr", "targetFormat": "16:9", "description": "",
            "accentColor": "#ffffff", "dna": {}, "isDefault": false, "archived": false,
            "projectCount": 0, "platform": "youtube", "externalChannelId": external_id,
        }))
        .unwrap()
    }

    fn identity(external_id: &str) -> VerifiedYouTubeChannelIdentity {
        VerifiedYouTubeChannelIdentity {
            external_channel_id: external_id.to_owned(),
            title: "Labo".to_owned(),
            external_handle: Some("@labo".to_owned()),
        }
    }

    #[test]
    fn the_consent_page_asks_for_a_renewable_read_only_access() {
        let url = Url::parse(
            &build_channel_oauth_authorize_url("client", "http://127.0.0.1:4567/oauth2/callback", "etat", "defi")
                .unwrap(),
        )
        .unwrap();
        let param = |name: &str| {
            url.query_pairs()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.into_owned())
                .unwrap_or_default()
        };
        assert_eq!(param("scope"), YOUTUBE_ANALYTICS_SCOPES);
        assert_eq!(param("state"), "etat");
        assert_eq!(param("code_challenge"), "defi");
        assert_eq!(param("access_type"), "offline");
        assert_eq!(param("prompt"), "consent");
        assert!(YOUTUBE_ANALYTICS_SCOPES.split(' ').all(|scope| scope.ends_with(".readonly")));
    }

    #[test]
    fn an_unchecked_permission_is_refused_before_saving() {
        assert!(ensure_analytics_scope(YOUTUBE_ANALYTICS_SCOPES).is_ok());
        assert_eq!(
            ensure_analytics_scope("https://www.googleapis.com/auth/youtube.readonly").unwrap_err().code,
            "analytics_scope_refused"
        );
    }

    #[test]
    fn a_channel_never_changes_identity_silently() {
        let channels = [channel("a", Some("UC_a")), channel("b", None)];
        assert!(ensure_identity_fits(&channels[0], &channels, &identity("UC_a")).is_ok());
        assert!(ensure_identity_fits(&channels[1], &channels, &identity("UC_b")).is_ok());
        assert_eq!(
            ensure_identity_fits(&channels[0], &channels, &identity("UC_c")).unwrap_err().code,
            "youtube_channel_mismatch"
        );
        assert_eq!(
            ensure_identity_fits(&channels[1], &channels, &identity("UC_a")).unwrap_err().code,
            "youtube_channel_already_linked"
        );
    }
}
