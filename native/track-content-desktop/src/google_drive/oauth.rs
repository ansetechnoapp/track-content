//! OAuth 2.0 Desktop loopback flow (RFC 8252 + PKCE S256) and Windows Credential
//! Manager storage via `keyring` for Google Drive API v3.

use base64::Engine;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use url::Url;

const KEYRING_SERVICE: &str = "track-content-desktop.google-drive-oauth";
const KEYRING_TOKEN_ACCOUNT: &str = "token-v1";
const KEYRING_CLIENT_SECRET_ACCOUNT: &str = "client-secret-v1";

pub const GOOGLE_AUTH_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const GOOGLE_TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
/// Full Drive scope is required so Track Content can read Google Docs and files
/// created by Gemini chats or dropped manually by the user inside project folders
/// (`drive.file` hides files not originally created by this OAuth client).
pub const GOOGLE_DRIVE_OAUTH_SCOPE: &str = "https://www.googleapis.com/auth/drive";

pub(crate) const DEFAULT_OAUTH_TIMEOUT_SECS: u64 = 180;
const TOKEN_REFRESH_SKEW_MS: i64 = 60_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OAuthTokenSet {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at_ms: i64,
    pub scope: String,
    pub token_type: String,
}

#[derive(Deserialize)]
struct GoogleTokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<i64>,
    #[serde(default)]
    scope: Option<String>,
    #[serde(default)]
    token_type: Option<String>,
}

#[derive(Deserialize)]
struct GoogleTokenErrorResponse {
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    error_description: Option<String>,
}

#[derive(Deserialize)]
struct GoogleClientFile {
    #[serde(default)]
    installed: Option<GoogleClientSection>,
    #[serde(default)]
    web: Option<GoogleClientSection>,
}

#[derive(Deserialize)]
struct GoogleClientSection {
    client_id: String,
    #[serde(default)]
    client_secret: Option<String>,
}

pub fn has_saved_oauth_token() -> bool {
    load_token_set().ok().flatten().is_some()
}

pub fn has_saved_client_secret() -> bool {
    load_client_secret().ok().flatten().is_some()
}

pub fn load_token_set() -> Result<Option<OAuthTokenSet>, String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_TOKEN_ACCOUNT)
        .map_err(|error| format!("Accès au coffre Windows impossible : {error}"))?;
    match entry.get_password() {
        Ok(raw) => {
            if raw.trim().is_empty() {
                return Ok(None);
            }
            serde_json::from_str::<OAuthTokenSet>(&raw)
                .map(Some)
                .map_err(|error| {
                    format!("Jeton OAuth Google Drive corrompu dans le coffre : {error}")
                })
        }
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(format!(
            "Lecture du jeton OAuth dans le coffre Windows impossible : {error}"
        )),
    }
}

pub fn save_token_set(tokens: &OAuthTokenSet) -> Result<(), String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_TOKEN_ACCOUNT)
        .map_err(|error| format!("Accès au coffre Windows impossible : {error}"))?;
    let serialized = serde_json::to_string(tokens)
        .map_err(|error| format!("Sérialisation du jeton OAuth impossible : {error}"))?;
    entry.set_password(&serialized).map_err(|error| {
        format!("Enregistrement du jeton OAuth dans le coffre Windows impossible : {error}")
    })
}

pub fn clear_token_set() -> Result<(), String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_TOKEN_ACCOUNT)
        .map_err(|error| format!("Accès au coffre Windows impossible : {error}"))?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(format!(
            "Suppression du jeton OAuth dans le coffre Windows impossible : {error}"
        )),
    }
}

pub fn load_client_secret() -> Result<Option<String>, String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_CLIENT_SECRET_ACCOUNT)
        .map_err(|error| format!("Accès au coffre Windows impossible : {error}"))?;
    match entry.get_password() {
        Ok(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                Ok(Some(trimmed.to_owned()))
            }
        }
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(format!(
            "Lecture du secret client OAuth dans le coffre Windows impossible : {error}"
        )),
    }
}

pub fn save_client_secret(secret: &str) -> Result<(), String> {
    let trimmed = secret.trim();
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_CLIENT_SECRET_ACCOUNT)
        .map_err(|error| format!("Accès au coffre Windows impossible : {error}"))?;
    if trimmed.is_empty() {
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(format!(
                "Suppression du secret client OAuth impossible : {error}"
            )),
        }
    } else {
        entry.set_password(trimmed).map_err(|error| {
            format!(
                "Enregistrement du secret client OAuth dans le coffre Windows impossible : {error}"
            )
        })
    }
}

/// Parses a `client_secret_*.json` file downloaded from Google Cloud Console
/// ("OAuth 2.0 Client ID -> Desktop app").
pub fn parse_google_oauth_client_json(raw: &str) -> Result<(String, Option<String>), String> {
    let parsed: GoogleClientFile = serde_json::from_str(raw)
        .map_err(|error| format!("Fichier client OAuth Google JSON invalide : {error}"))?;
    let section = if let Some(installed) = parsed.installed {
        installed
    } else if parsed.web.is_some() {
        return Err(
            "Ce fichier JSON correspond à un client « Application Web ». Crée plutôt un identifiant OAuth de type « Application de bureau » (Desktop app) dans Google Cloud Console."
                .to_owned(),
        );
    } else {
        return Err(
            "Section `installed` absente du fichier JSON OAuth Google (attendu : client « Application de bureau »)."
                .to_owned(),
        );
    };
    let client_id = section.client_id.trim().to_owned();
    if client_id.is_empty() {
        return Err("Le champ `client_id` est vide dans le fichier JSON OAuth.".to_owned());
    }
    let client_secret = section
        .client_secret
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    Ok((client_id, client_secret))
}

pub fn import_google_oauth_client_file(path: &Path) -> Result<(String, bool), String> {
    let raw = fs::read_to_string(path).map_err(|error| {
        format!(
            "Impossible de lire le fichier client OAuth {} : {error}",
            path.display()
        )
    })?;
    let (client_id, client_secret) = parse_google_oauth_client_json(&raw)?;
    let has_secret = client_secret.is_some();
    if let Some(secret) = client_secret {
        save_client_secret(&secret)?;
    }
    Ok((client_id, has_secret))
}

/// Generates an RFC 7636 PKCE `(code_verifier, code_challenge)` pair using
/// 256 bits of OS-backed random UUID entropy.
pub fn generate_pkce_pair() -> (String, String) {
    let mut entropy = [0u8; 32];
    entropy[..16].copy_from_slice(uuid::Uuid::new_v4().as_bytes());
    entropy[16..].copy_from_slice(uuid::Uuid::new_v4().as_bytes());
    let verifier = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(entropy);
    let digest = Sha256::digest(verifier.as_bytes());
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest);
    (verifier, challenge)
}

pub(crate) fn build_pkce_authorize_url_for_scope(
    auth_endpoint: &str,
    client_id: &str,
    redirect_uri: &str,
    scope: &str,
    state: &str,
    code_challenge: &str,
    extra_params: &[(&str, &str)],
) -> Result<String, String> {
    if client_id.trim().is_empty() {
        return Err("L’identifiant client OAuth (`client_id`) est requis.".to_owned());
    }
    let mut url =
        Url::parse(auth_endpoint).map_err(|error| format!("URL OAuth invalide : {error}"))?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs
            .append_pair("client_id", client_id.trim())
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("response_type", "code")
            .append_pair("scope", scope)
            .append_pair("state", state)
            .append_pair("code_challenge", code_challenge)
            .append_pair("code_challenge_method", "S256");
        for (key, value) in extra_params {
            pairs.append_pair(key, value);
        }
    }
    Ok(url.into())
}

pub fn build_pkce_authorize_url(
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    code_challenge: &str,
) -> Result<String, String> {
    build_pkce_authorize_url_for_scope(
        GOOGLE_AUTH_ENDPOINT,
        client_id,
        redirect_uri,
        GOOGLE_DRIVE_OAUTH_SCOPE,
        state,
        code_challenge,
        &[("access_type", "offline"), ("prompt", "consent")],
    )
}

/// Runs the interactive OAuth 2.0 loopback flow: opens the default browser,
/// captures the callback on `127.0.0.1:<ephemeral>`, exchanges the code for
/// tokens, and saves them securely in the Windows Credential Manager.
pub fn connect_interactive_loopback(
    client_id: &str,
    client_secret: Option<&str>,
) -> Result<OAuthTokenSet, String> {
    let client_id = client_id.trim();
    if client_id.is_empty() {
        return Err(
            "Renseigne d’abord ton OAuth Client ID (ou importe le fichier client_secret_*.json de Google Cloud Console)."
                .to_owned(),
        );
    }

    let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| {
        format!("Impossible d’ouvrir le port local de retour OAuth (127.0.0.1) : {error}")
    })?;
    let port = listener
        .local_addr()
        .map_err(|error| format!("Port local OAuth introuvable : {error}"))?
        .port();
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("Configuration non-bloquante OAuth impossible : {error}"))?;

    let redirect_uri = format!("http://127.0.0.1:{port}/oauth2/callback");
    let state = uuid::Uuid::new_v4().simple().to_string();
    let (code_verifier, code_challenge) = generate_pkce_pair();
    let authorize_url =
        build_pkce_authorize_url(client_id, &redirect_uri, &state, &code_challenge)?;

    open_in_system_browser(&authorize_url)?;

    let auth_code = wait_for_oauth_callback(&listener, &state, DEFAULT_OAUTH_TIMEOUT_SECS)?;
    let http = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|error| format!("Client HTTP OAuth indisponible : {error}"))?;

    let tokens = exchange_authorization_code(
        &http,
        GOOGLE_TOKEN_ENDPOINT,
        client_id,
        client_secret,
        &auth_code,
        &code_verifier,
        &redirect_uri,
    )?;
    save_token_set(&tokens)?;
    Ok(tokens)
}

pub fn exchange_authorization_code(
    http: &Client,
    token_endpoint: &str,
    client_id: &str,
    client_secret: Option<&str>,
    code: &str,
    code_verifier: &str,
    redirect_uri: &str,
) -> Result<OAuthTokenSet, String> {
    let mut form: Vec<(&str, &str)> = vec![
        ("grant_type", "authorization_code"),
        ("code", code),
        ("client_id", client_id),
        ("redirect_uri", redirect_uri),
        ("code_verifier", code_verifier),
    ];
    if let Some(secret) = client_secret.filter(|s| !s.trim().is_empty()) {
        form.push(("client_secret", secret));
    }

    let response = http
        .post(token_endpoint)
        .form(&form)
        .send()
        .map_err(|error| format!("Échange de jeton OAuth Google échoué : {error}"))?;
    parse_token_http_response(response, None)
}

pub fn refresh_access_token(
    http: &Client,
    token_endpoint: &str,
    client_id: &str,
    client_secret: Option<&str>,
    current: &OAuthTokenSet,
) -> Result<OAuthTokenSet, String> {
    let refresh_token = current
        .refresh_token
        .as_deref()
        .filter(|t| !t.trim().is_empty())
        .ok_or_else(|| {
            "Aucun refresh_token Google Drive disponible : reconnecte ton compte dans Paramètres → Google Drive."
                .to_owned()
        })?;

    let mut form: Vec<(&str, &str)> = vec![
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
        ("client_id", client_id),
    ];
    if let Some(secret) = client_secret.filter(|s| !s.trim().is_empty()) {
        form.push(("client_secret", secret));
    }

    let response = http
        .post(token_endpoint)
        .form(&form)
        .send()
        .map_err(|error| format!("Renouvellement du jeton Google Drive échoué : {error}"))?;
    parse_token_http_response(response, Some(refresh_token.to_owned()))
}

pub fn ensure_valid_access_token(
    http: &Client,
    token_endpoint: &str,
    client_id: &str,
    client_secret: Option<&str>,
) -> Result<String, String> {
    let current = load_token_set()?.ok_or_else(|| {
        "Compte Google Drive non connecté. Clique sur « Connecter mon compte Google » dans Paramètres → Google Drive (ou lance `google-drive auth-connect`)."
            .to_owned()
    })?;
    let now = current_unix_ms();
    if current.expires_at_ms > now + TOKEN_REFRESH_SKEW_MS && !current.access_token.is_empty() {
        return Ok(current.access_token);
    }
    let refreshed = refresh_access_token(http, token_endpoint, client_id, client_secret, &current)?;
    save_token_set(&refreshed)?;
    Ok(refreshed.access_token)
}

fn parse_token_http_response(
    response: reqwest::blocking::Response,
    fallback_refresh_token: Option<String>,
) -> Result<OAuthTokenSet, String> {
    let status = response.status();
    let body = response
        .text()
        .map_err(|error| format!("Réponse OAuth Google illisible : {error}"))?;
    if !status.is_success() {
        let detail = serde_json::from_str::<GoogleTokenErrorResponse>(&body)
            .ok()
            .and_then(|err| match (err.error, err.error_description) {
                (Some(code), Some(desc)) => Some(format!("{code} : {desc}")),
                (Some(code), None) => Some(code),
                _ => None,
            })
            .unwrap_or_else(|| format!("HTTP {}", status.as_u16()));
        if detail.contains("invalid_grant") {
            return Err(format!(
                "Session Google Drive expirée ou révoquée ({detail}). Reconnecte ton compte dans Paramètres → Google Drive (en mode Testing Google Cloud, la session expire après 7 jours)."
            ));
        }
        return Err(format!("Erreur OAuth Google ({detail})."));
    }

    let parsed: GoogleTokenResponse = serde_json::from_str(&body)
        .map_err(|error| format!("Réponse JSON de jeton OAuth invalide : {error}"))?;
    let expires_in_secs = parsed.expires_in.unwrap_or(3600).max(60);
    let expires_at_ms = current_unix_ms().saturating_add(expires_in_secs.saturating_mul(1000));
    Ok(OAuthTokenSet {
        access_token: parsed.access_token,
        refresh_token: parsed.refresh_token.or(fallback_refresh_token),
        expires_at_ms,
        scope: parsed
            .scope
            .unwrap_or_else(|| GOOGLE_DRIVE_OAUTH_SCOPE.to_owned()),
        token_type: parsed.token_type.unwrap_or_else(|| "Bearer".to_owned()),
    })
}

pub(crate) fn wait_for_oauth_callback(
    listener: &TcpListener,
    expected_state: &str,
    timeout_secs: u64,
) -> Result<String, String> {
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    loop {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buffer = [0u8; 8192];
                let bytes_read = stream.read(&mut buffer).unwrap_or(0);
                let request_text = String::from_utf8_lossy(&buffer[..bytes_read]);
                let first_line = request_text.lines().next().unwrap_or("");
                let target = first_line.split_whitespace().nth(1).unwrap_or("/");
                if target.starts_with("/favicon") {
                    let _ =
                        stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                    continue;
                }
                let parsed = parse_callback_query(target, expected_state);
                let (status_line, html) = match &parsed {
                    Ok(_) => (
                        "HTTP/1.1 200 OK",
                        "<!doctype html><html lang=\"fr\"><meta charset=\"utf-8\"><body style=\"font-family:Segoe UI,sans-serif;max-width:520px;margin:48px auto;padding:24px;background:#111;color:#eee;border-radius:12px\"><h2>Connexion Google Drive r&eacute;ussie</h2><p>Tu peux fermer cet onglet et revenir dans <strong>Track Content</strong>.</p></body></html>",
                    ),
                    Err(err) => (
                        "HTTP/1.1 400 Bad Request",
                        if err.contains("access_denied") {
                            "<!doctype html><html lang=\"fr\"><meta charset=\"utf-8\"><body style=\"font-family:Segoe UI,sans-serif;max-width:520px;margin:48px auto;padding:24px;background:#111;color:#f88;border-radius:12px\"><h2>Autorisation annul&eacute;e</h2><p>Tu peux fermer cet onglet et r&eacute;essayer dans Track Content.</p></body></html>"
                        } else {
                            "<!doctype html><html lang=\"fr\"><meta charset=\"utf-8\"><body style=\"font-family:Segoe UI,sans-serif;max-width:520px;margin:48px auto;padding:24px;background:#111;color:#f88;border-radius:12px\"><h2>Erreur de connexion OAuth</h2><p>Reviens dans Track Content pour voir le d&eacute;tail.</p></body></html>"
                        },
                    ),
                };
                let response = format!(
                    "{status_line}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
                    html.len()
                );
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
                return parsed;
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return Err(format!(
                        "Délai d’attente dépassé ({timeout_secs} s) pour l’autorisation Google Drive dans le navigateur."
                    ));
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(error) => {
                return Err(format!("Erreur d’écoute du callback OAuth local : {error}"));
            }
        }
    }
}

pub fn parse_callback_query(target: &str, expected_state: &str) -> Result<String, String> {
    let full = format!("http://127.0.0.1{target}");
    let url =
        Url::parse(&full).map_err(|error| format!("URL de callback OAuth invalide : {error}"))?;
    if url.path() != "/oauth2/callback" {
        return Err(format!(
            "Chemin de callback OAuth inattendu : {}",
            url.path()
        ));
    }
    let params: HashMap<String, String> = url.query_pairs().into_owned().collect();
    if let Some(err) = params.get("error") {
        let desc = params
            .get("error_description")
            .map(|d| format!(" ({d})"))
            .unwrap_or_default();
        return Err(format!("Autorisation Google Drive refusée : {err}{desc}"));
    }
    let received_state = params
        .get("state")
        .ok_or_else(|| "Paramètre OAuth `state` absent du callback.".to_owned())?;
    if received_state != expected_state {
        return Err(
            "Paramètre OAuth `state` incohérent (tentative rejetée par sécurité).".to_owned(),
        );
    }
    let code = params
        .get("code")
        .map(|c| c.trim().to_owned())
        .filter(|c| !c.is_empty())
        .ok_or_else(|| "Code d’autorisation OAuth absent du callback Google.".to_owned())?;
    Ok(code)
}

pub fn open_in_system_browser(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        crate::system_command::background_command("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn()
            .map(|_| ())
            .map_err(|error| {
                format!("Impossible d’ouvrir le navigateur système pour Google Drive : {error}")
            })
    }
    #[cfg(not(windows))]
    {
        let _ = url;
        Err(
            "Ouverture automatique du navigateur non prise en charge hors Windows."
                .to_owned(),
        )
    }
}

pub(crate) fn current_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{
        GOOGLE_DRIVE_OAUTH_SCOPE, build_pkce_authorize_url, generate_pkce_pair,
        parse_callback_query, parse_google_oauth_client_json,
    };

    #[test]
    fn pkce_pair_generates_distinct_verifier_and_s256_challenge() {
        let (v1, c1) = generate_pkce_pair();
        let (v2, c2) = generate_pkce_pair();
        assert_ne!(v1, v2);
        assert_ne!(c1, c2);
        assert!(v1.len() >= 43);
        assert_eq!(c1.len(), 43); // 32-byte SHA-256 base64url without padding
    }

    #[test]
    fn authorize_url_uses_full_drive_scope_for_gemini_visibility() {
        let url = build_pkce_authorize_url(
            "demo.apps.googleusercontent.com",
            "http://127.0.0.1:4242/oauth2/callback",
            "state-abc",
            "challenge-xyz",
        )
        .unwrap();
        assert!(url.contains("code_challenge_method=S256"));
        assert!(url.contains("access_type=offline"));
        assert!(url.contains(&urlencoding_scope(GOOGLE_DRIVE_OAUTH_SCOPE)));
    }

    fn urlencoding_scope(scope: &str) -> String {
        scope.replace(':', "%3A").replace('/', "%2F")
    }

    #[test]
    fn parses_desktop_installed_client_json_and_rejects_web_client() {
        let ok_json = r#"{"installed":{"client_id":"123.apps.googleusercontent.com","client_secret":"GOCSPX-secret"}}"#;
        let (id, secret) = parse_google_oauth_client_json(ok_json).unwrap();
        assert_eq!(id, "123.apps.googleusercontent.com");
        assert_eq!(secret.as_deref(), Some("GOCSPX-secret"));

        let web_json = r#"{"web":{"client_id":"456.apps.googleusercontent.com"}}"#;
        assert!(parse_google_oauth_client_json(web_json).is_err());
    }

    #[test]
    fn callback_query_validates_state_and_handles_errors() {
        let code = parse_callback_query("/oauth2/callback?code=abc123&state=s1", "s1").unwrap();
        assert_eq!(code, "abc123");
        assert!(parse_callback_query("/oauth2/callback?code=abc123&state=wrong", "s1").is_err());
        assert!(parse_callback_query("/oauth2/callback?error=access_denied", "s1").is_err());
    }
}
