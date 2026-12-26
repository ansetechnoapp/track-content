//! Moteur OAuth 2.0 navigateur (YouTube PKCE, GitHub Device Flow RFC 8628,
//! Hugging Face PKCE S256).

use super::oauth_clients::{
    clients_registry_path, record_oauth_success_at, validate_oauth_client_id,
};
use crate::editing_studio::asset_vault::VaultProvider;
use crate::editing_studio::asset_vault::keyring::{SecretInput, save_provider};
use crate::editing_studio::voice_studio::keyring_store::mask_api_key;
use crate::google_drive::oauth::{
    GOOGLE_AUTH_ENDPOINT, GOOGLE_TOKEN_ENDPOINT, OAuthTokenSet,
    build_pkce_authorize_url_for_scope, current_unix_ms, exchange_authorization_code,
    generate_pkce_pair, open_in_system_browser, wait_for_oauth_callback,
};
use reqwest::blocking::Client;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::net::TcpListener;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

pub const YOUTUBE_READONLY_SCOPE: &str = "https://www.googleapis.com/auth/youtube.readonly";
pub const GITHUB_DEVICE_CODE_URL: &str = "https://github.com/login/device/code";
pub const GITHUB_TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
pub const HUGGINGFACE_AUTH_ENDPOINT: &str = "https://huggingface.co/oauth/authorize";
pub const HUGGINGFACE_TOKEN_ENDPOINT: &str = "https://huggingface.co/oauth/token";
pub const HUGGINGFACE_SCOPE: &str = "openid profile read-repos";
/// Strictement inférieur au timeout RPC WebSocket (180 s) pour éviter un blocage silencieux.
pub const PKCE_LOOPBACK_TIMEOUT_SECS: u64 = 150;

const MAX_PENDING_DEVICE_SESSIONS: usize = 16;

pub fn validate_oauth_provider_for_disconnect(provider: &str) -> Result<&'static str, String> {
    match provider.trim() {
        "google_drive" => Ok("google_drive"),
        "youtube" => Ok("youtube"),
        "github" => Ok("github"),
        "hf" => Ok("hf"),
        other => Err(format!(
            "Fournisseur OAuth non pris en charge : « {other} » (attendu : google_drive, youtube, github ou hf)."
        )),
    }
}

/// Valide le statut HTTP avant de parser la réponse JSON (fonction pure).
pub fn parse_http_json(status: u16, body: &str, label: &str) -> Result<Value, String> {
    if (200..300).contains(&status) {
        return serde_json::from_str::<Value>(body)
            .map_err(|error| format!("Réponse JSON {label} invalide : {error}"));
    }
    let detail = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| {
            value
                .get("error_description")
                .or_else(|| value.get("message"))
                .or_else(|| value.get("error"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| format!("HTTP {status}"));
    Err(format!("{label} a refusé la requête (HTTP {status}) : {detail}"))
}

// --- GitHub Device Flow (RFC 8628) ----------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitHubDeviceStartInternal {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GitHubPollOutcome {
    Connected { access_token: String },
    Pending,
    SlowDown,
    Expired,
    Denied,
    Error(String),
}

#[derive(Clone, Debug)]
struct PendingDeviceSession {
    client_id: String,
    device_code: String,
    expires_at_ms: i64,
    interval: u64,
}

#[derive(Default)]
pub struct DeviceSessionStore {
    sessions: HashMap<String, PendingDeviceSession>,
}

impl DeviceSessionStore {
    pub fn insert(
        &mut self,
        client_id: String,
        start: &GitHubDeviceStartInternal,
        now_ms: i64,
    ) -> Value {
        self.purge_expired(now_ms);
        if self.sessions.len() >= MAX_PENDING_DEVICE_SESSIONS
            && let Some(oldest_key) = self
                .sessions
                .iter()
                .min_by_key(|(_, session)| session.expires_at_ms)
                .map(|(key, _)| key.clone())
        {
            self.sessions.remove(&oldest_key);
        }
        let session_id = uuid::Uuid::new_v4().simple().to_string();
        let expires_at_ms =
            now_ms.saturating_add((start.expires_in.min(3600) as i64).saturating_mul(1000));
        self.sessions.insert(
            session_id.clone(),
            PendingDeviceSession {
                client_id,
                device_code: start.device_code.clone(),
                expires_at_ms,
                interval: start.interval.max(5),
            },
        );
        // Jamais de `device_code` dans la charge utile retournée à l'UI ou à la CLI.
        json!({
            "ok": true,
            "mode": "device_flow",
            "provider": "github",
            "sessionId": session_id,
            "userCode": start.user_code,
            "verificationUri": start.verification_uri,
            "expiresIn": start.expires_in,
            "interval": start.interval.max(5),
        })
    }

    pub fn purge_expired(&mut self, now_ms: i64) {
        self.sessions
            .retain(|_, session| session.expires_at_ms > now_ms);
    }

    pub fn get_active(&mut self, session_id: &str, now_ms: i64) -> Option<(String, String, u64)> {
        self.purge_expired(now_ms);
        let session = self.sessions.get(session_id)?;
        Some((
            session.client_id.clone(),
            session.device_code.clone(),
            session.interval,
        ))
    }

    pub fn bump_interval(&mut self, session_id: &str) -> u64 {
        if let Some(session) = self.sessions.get_mut(session_id) {
            session.interval = session.interval.saturating_add(5).min(60);
            session.interval
        } else {
            10
        }
    }

    pub fn remove(&mut self, session_id: &str) {
        self.sessions.remove(session_id);
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.sessions.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty()
    }
}

fn device_store() -> &'static Mutex<DeviceSessionStore> {
    static STORE: OnceLock<Mutex<DeviceSessionStore>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(DeviceSessionStore::default()))
}

pub fn parse_github_device_code_response(
    value: &Value,
) -> Result<GitHubDeviceStartInternal, String> {
    if let Some(err) = value.get("error").and_then(Value::as_str) {
        let desc = value
            .get("error_description")
            .and_then(Value::as_str)
            .unwrap_or(err);
        return Err(format!("GitHub Device Flow refusé : {desc}"));
    }
    let device_code = value
        .get("device_code")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Champ device_code absent de la réponse GitHub.".to_owned())?
        .to_owned();
    let user_code = value
        .get("user_code")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Champ user_code absent de la réponse GitHub.".to_owned())?
        .to_owned();
    let verification_uri = value
        .get("verification_uri")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Champ verification_uri absent de la réponse GitHub.".to_owned())?
        .to_owned();
    if !verification_uri.starts_with("https://github.com/") {
        return Err(
            "URL de vérification GitHub rejetée par sécurité (doit commencer par https://github.com/)."
                .to_owned(),
        );
    }
    let expires_in = value
        .get("expires_in")
        .and_then(Value::as_u64)
        .unwrap_or(900)
        .max(60);
    let interval = value
        .get("interval")
        .and_then(Value::as_u64)
        .unwrap_or(5)
        .max(5);
    Ok(GitHubDeviceStartInternal {
        device_code,
        user_code,
        verification_uri,
        expires_in,
        interval,
    })
}

pub fn parse_github_device_poll_response(value: &Value) -> GitHubPollOutcome {
    if let Some(token) = value
        .get("access_token")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return GitHubPollOutcome::Connected {
            access_token: token.to_owned(),
        };
    }
    match value.get("error").and_then(Value::as_str).unwrap_or("") {
        "authorization_pending" => GitHubPollOutcome::Pending,
        "slow_down" => GitHubPollOutcome::SlowDown,
        "expired_token" => GitHubPollOutcome::Expired,
        "access_denied" => GitHubPollOutcome::Denied,
        other => {
            let desc = value
                .get("error_description")
                .and_then(Value::as_str)
                .unwrap_or(if other.is_empty() {
                    "réponse GitHub inattendue"
                } else {
                    other
                });
            GitHubPollOutcome::Error(desc.to_owned())
        }
    }
}

pub(crate) fn http_client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(30))
        .https_only(true)
        .user_agent("TrackContentDesktop")
        .build()
        .map_err(|error| format!("Client HTTP OAuth indisponible : {error}"))
}

pub fn start_github_device_flow(client_id: &str) -> Result<Value, String> {
    let client_id = validate_oauth_client_id(client_id)?;
    let http = http_client()?;
    let response = http
        .post(GITHUB_DEVICE_CODE_URL)
        .header("Accept", "application/json")
        .form(&[("client_id", client_id.as_str()), ("scope", "repo")])
        .send()
        .map_err(|error| {
            format!(
                "Démarrage GitHub Device Flow impossible : {}",
                error.without_url()
            )
        })?;
    let status = response.status().as_u16();
    let raw = response.text().map_err(|error| {
        format!(
            "Réponse GitHub Device Flow illisible : {}",
            error.without_url()
        )
    })?;
    let body = parse_http_json(status, &raw, "GitHub")?;
    let parsed = parse_github_device_code_response(&body)?;
    open_in_system_browser(&parsed.verification_uri)?;
    let payload = device_store()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(client_id, &parsed, current_unix_ms());
    Ok(payload)
}

pub fn poll_github_device_flow(session_id: &str) -> Result<Value, String> {
    let sid = session_id.trim();
    if sid.is_empty() {
        return Err("Le paramètre sessionId est requis.".to_owned());
    }
    let Some((client_id, device_code, interval)) = device_store()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_active(sid, current_unix_ms())
    else {
        return Ok(json!({
            "ok": true,
            "status": "expired",
            "message": "Session GitHub expirée ou inconnue. Relancez la connexion.",
        }));
    };
    let http = http_client()?;
    let response = http
        .post(GITHUB_TOKEN_URL)
        .header("Accept", "application/json")
        .form(&[
            ("client_id", client_id.as_str()),
            ("device_code", device_code.as_str()),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ])
        .send()
        .map_err(|error| {
            format!(
                "Sondage GitHub Device Flow impossible : {}",
                error.without_url()
            )
        })?;
    let status = response.status().as_u16();
    let raw = response.text().map_err(|error| {
        format!(
            "Réponse GitHub Token illisible : {}",
            error.without_url()
        )
    })?;
    let body = parse_http_json(status, &raw, "GitHub")?;
    match parse_github_device_poll_response(&body) {
        GitHubPollOutcome::Connected { access_token } => {
            save_provider(
                VaultProvider::Github,
                &SecretInput {
                    token: Some(&access_token),
                    ..Default::default()
                },
            )?;
            let hint = mask_api_key(&access_token);
            record_oauth_success_at(&clients_registry_path()?, "github", "oauth2_device", &hint)?;
            device_store()
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(sid);
            Ok(json!({
                "ok": true,
                "status": "connected",
                "provider": "github",
                "maskedHint": hint,
            }))
        }
        GitHubPollOutcome::Pending => Ok(json!({
            "ok": true,
            "status": "pending",
            "interval": interval,
        })),
        GitHubPollOutcome::SlowDown => {
            let next_interval = device_store()
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .bump_interval(sid);
            Ok(json!({
                "ok": true,
                "status": "pending",
                "interval": next_interval,
            }))
        }
        GitHubPollOutcome::Expired => {
            device_store()
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(sid);
            Ok(json!({
                "ok": true,
                "status": "expired",
                "message": "Le code GitHub a expiré. Relancez la connexion.",
            }))
        }
        GitHubPollOutcome::Denied => {
            device_store()
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(sid);
            Ok(json!({
                "ok": true,
                "status": "denied",
                "message": "Autorisation GitHub refusée dans le navigateur.",
            }))
        }
        GitHubPollOutcome::Error(msg) => {
            device_store()
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(sid);
            Err(format!("Erreur GitHub OAuth : {msg}"))
        }
    }
}

// --- Hugging Face OAuth 2.0 PKCE ------------------------------------------------------------

pub fn build_huggingface_authorize_url(
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    code_challenge: &str,
) -> Result<String, String> {
    build_pkce_authorize_url_for_scope(
        HUGGINGFACE_AUTH_ENDPOINT,
        client_id,
        redirect_uri,
        HUGGINGFACE_SCOPE,
        state,
        code_challenge,
        &[],
    )
}

pub fn parse_huggingface_token_response(value: &Value) -> Result<String, String> {
    if let Some(err) = value.get("error").and_then(Value::as_str) {
        let desc = value
            .get("error_description")
            .and_then(Value::as_str)
            .unwrap_or(err);
        return Err(format!("Erreur OAuth Hugging Face : {desc}"));
    }
    value
        .get("access_token")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "Champ access_token absent de la réponse Hugging Face.".to_owned())
}

pub fn connect_huggingface_oauth(client_id: &str) -> Result<Value, String> {
    let client_id = validate_oauth_client_id(client_id)?;
    let (listener, redirect_uri) = bind_loopback_listener()?;
    let state = uuid::Uuid::new_v4().simple().to_string();
    let (code_verifier, code_challenge) = generate_pkce_pair();
    let authorize_url =
        build_huggingface_authorize_url(&client_id, &redirect_uri, &state, &code_challenge)?;
    open_in_system_browser(&authorize_url)?;
    let auth_code = wait_for_oauth_callback(&listener, &state, PKCE_LOOPBACK_TIMEOUT_SECS)?;
    let http = http_client()?;
    let response = http
        .post(HUGGINGFACE_TOKEN_ENDPOINT)
        .header("Accept", "application/json")
        .form(&[
            ("grant_type", "authorization_code"),
            ("client_id", client_id.as_str()),
            ("code", auth_code.as_str()),
            ("redirect_uri", redirect_uri.as_str()),
            ("code_verifier", code_verifier.as_str()),
        ])
        .send()
        .map_err(|error| {
            format!(
                "Échange de jeton Hugging Face échoué : {}",
                error.without_url()
            )
        })?;
    let status = response.status().as_u16();
    let raw = response.text().map_err(|error| {
        format!(
            "Réponse Hugging Face illisible : {}",
            error.without_url()
        )
    })?;
    let body = parse_http_json(status, &raw, "Hugging Face")?;
    let token = parse_huggingface_token_response(&body)?;
    save_provider(
        VaultProvider::HuggingFace,
        &SecretInput {
            token: Some(&token),
            ..Default::default()
        },
    )?;
    let hint = mask_api_key(&token);
    record_oauth_success_at(&clients_registry_path()?, "hf", "oauth2_pkce", &hint)?;
    Ok(json!({
        "ok": true,
        "mode": "oauth2_pkce",
        "provider": "hf",
        "status": "connected",
        "maskedHint": hint,
    }))
}

// --- YouTube Data API v3 OAuth 2.0 PKCE -----------------------------------------------------

pub fn build_youtube_authorize_url(
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    code_challenge: &str,
) -> Result<String, String> {
    build_pkce_authorize_url_for_scope(
        GOOGLE_AUTH_ENDPOINT,
        client_id,
        redirect_uri,
        YOUTUBE_READONLY_SCOPE,
        state,
        code_challenge,
        &[("access_type", "offline"), ("prompt", "consent")],
    )
}

pub fn connect_youtube_oauth(
    account_id: &str,
    client_id: &str,
    client_secret: Option<&str>,
) -> Result<OAuthTokenSet, String> {
    let client_id = client_id.trim();
    if client_id.is_empty() {
        return Err(
            "Importez d'abord le fichier client_secret_*.json dans la carte Google Drive pour activer YouTube OAuth."
                .to_owned(),
        );
    }
    let (listener, redirect_uri) = bind_loopback_listener()?;
    let state = uuid::Uuid::new_v4().simple().to_string();
    let (code_verifier, code_challenge) = generate_pkce_pair();
    let authorize_url =
        build_youtube_authorize_url(client_id, &redirect_uri, &state, &code_challenge)?;
    open_in_system_browser(&authorize_url)?;
    let auth_code = wait_for_oauth_callback(&listener, &state, PKCE_LOOPBACK_TIMEOUT_SECS)?;
    let http = http_client()?;
    let tokens = exchange_authorization_code(
        &http,
        GOOGLE_TOKEN_ENDPOINT,
        client_id,
        client_secret,
        &auth_code,
        &code_verifier,
        &redirect_uri,
    )?;
    crate::creators_radar::keyring_store::save_youtube_oauth_token(account_id, &tokens)
        .map_err(|error| error.message)?;
    Ok(tokens)
}

pub(crate) fn bind_loopback_listener() -> Result<(TcpListener, String), String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| {
        format!("Impossible d'ouvrir le port local de retour OAuth (127.0.0.1) : {error}")
    })?;
    let port = listener
        .local_addr()
        .map_err(|error| format!("Port local OAuth introuvable : {error}"))?
        .port();
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("Configuration non-bloquante OAuth impossible : {error}"))?;
    Ok((listener, format!("http://127.0.0.1:{port}/oauth2/callback")))
}
