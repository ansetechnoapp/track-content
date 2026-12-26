//! Appels HTTP aux API Google de statistiques et lecture commune de leurs refus.

use super::{AnalyticsError, AnalyticsResult};
use reqwest::blocking::{Client, RequestBuilder};
use serde_json::Value;
use std::time::Duration;
use url::Url;

pub struct GoogleApi {
    client: Client,
    /// Nom affiché dans les erreurs, identique à celui de Google Cloud.
    service: &'static str,
}

impl GoogleApi {
    pub fn new(service: &'static str) -> AnalyticsResult<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .https_only(true)
            .user_agent("TrackContentDesktop")
            .build()
            .map_err(|error| {
                AnalyticsError::new("http_init_error", format!("Client HTTP : {error}"))
            })?;
        Ok(Self { client, service })
    }

    pub fn get(&self, url: &Url, access_token: &str) -> AnalyticsResult<String> {
        ensure_google_host(url)?;
        self.send(self.client.get(url.clone()), access_token)
    }

    pub fn post_json(&self, url: &Url, access_token: &str, body: &Value) -> AnalyticsResult<String> {
        ensure_google_host(url)?;
        self.send(self.client.post(url.clone()).json(body), access_token)
    }

    fn send(&self, request: RequestBuilder, access_token: &str) -> AnalyticsResult<String> {
        let unreachable = |error: reqwest::Error| {
            AnalyticsError::new(
                "network_error",
                format!("{} injoignable : {}", self.service, error.without_url()),
            )
        };
        let response = request
            .bearer_auth(access_token.trim())
            .send()
            .map_err(unreachable)?;
        let status = response.status().as_u16();
        let body = response.text().map_err(unreachable)?;
        if (200..300).contains(&status) {
            Ok(body)
        } else {
            Err(refusal(self.service, status, &body))
        }
    }
}

/// Le jeton de la chaîne ne part que vers Google, même si une réponse fournit l’adresse suivante.
pub fn ensure_google_host(url: &Url) -> AnalyticsResult<()> {
    let google = url
        .host_str()
        .is_some_and(|host| host.ends_with(".googleapis.com"));
    if url.scheme() == "https" && google {
        return Ok(());
    }
    Err(AnalyticsError::new(
        "untrusted_download_url",
        "Google a renvoyé une adresse hors googleapis.com : le jeton n’y est pas envoyé.",
    ))
}

/// Traduit un refus de Google en une cause que l’utilisateur peut corriger.
pub fn refusal(service: &str, status: u16, body: &str) -> AnalyticsError {
    let payload: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let text = |pointer: &str| payload.pointer(pointer).and_then(Value::as_str).unwrap_or("");
    let reason = text("/error/errors/0/reason");
    let detail = payload
        .pointer("/error/details")
        .and_then(Value::as_array)
        .and_then(|details| details.iter().find_map(|item| item.get("reason")?.as_str()))
        .unwrap_or("");
    let is = |names: &[&str]| names.contains(&reason) || names.contains(&detail);

    if is(&["accessNotConfigured", "SERVICE_DISABLED"]) {
        return AnalyticsError::new(
            "google_api_disabled",
            format!("Active « {service} » dans ton projet Google Cloud, puis réessaie."),
        );
    }
    if is(&["quotaExceeded", "dailyLimitExceeded", "rateLimitExceeded", "RATE_LIMIT_EXCEEDED"])
        || status == 429
    {
        return AnalyticsError::new(
            "google_quota_exceeded",
            format!("Le quota gratuit de « {service} » est atteint. Réessaie plus tard."),
        );
    }
    let missing_scope = is(&["insufficientPermissions", "ACCESS_TOKEN_SCOPE_INSUFFICIENT"]);
    if status == 401 || missing_scope {
        return reauth_required();
    }
    if status == 404 {
        return AnalyticsError::new(
            "google_not_found",
            format!("« {service} » ne trouve pas l’élément demandé."),
        );
    }
    let cause = match (reason, text("/error/message")) {
        ("", "") => String::new(),
        ("", message) => format!(" : {message}"),
        (reason, _) => format!(" : {reason}"),
    };
    AnalyticsError::new(
        "google_http_error",
        format!("« {service} » a refusé la requête (HTTP {status}{cause})."),
    )
}

/// Seule erreur qui demande une nouvelle connexion ; les chiffres enregistrés restent en place.
pub fn reauth_required() -> AnalyticsError {
    AnalyticsError::new(
        "reauth_required",
        "Google demande une nouvelle connexion pour cette chaîne. Les chiffres déjà enregistrés restent affichés.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn google_refusals_name_what_the_user_can_fix() {
        let code = |status: u16, body: Value| refusal("YouTube Analytics API", status, &body.to_string()).code;
        assert_eq!(
            code(401, json!({ "error": { "code": 401, "message": "Invalid Credentials", "status": "UNAUTHENTICATED" } })),
            "reauth_required"
        );
        assert_eq!(
            code(403, json!({ "error": { "errors": [{ "reason": "insufficientPermissions" }] } })),
            "reauth_required"
        );
        assert_eq!(
            code(403, json!({ "error": { "details": [{ "reason": "ACCESS_TOKEN_SCOPE_INSUFFICIENT" }] } })),
            "reauth_required"
        );
        assert_eq!(
            code(403, json!({ "error": { "details": [{ "@type": "x" }, { "reason": "SERVICE_DISABLED" }] } })),
            "google_api_disabled"
        );
        assert_eq!(
            code(403, json!({ "error": { "errors": [{ "reason": "quotaExceeded" }] } })),
            "google_quota_exceeded"
        );
        assert_eq!(code(404, json!({})), "google_not_found");
        let other = refusal("YouTube Analytics API", 400, "<html>");
        assert_eq!(other.code, "google_http_error");
        assert!(other.message.contains("HTTP 400"));
    }

    #[test]
    fn the_token_never_leaves_google() {
        let allowed = |raw: &str| ensure_google_host(&Url::parse(raw).unwrap()).is_ok();
        assert!(allowed("https://youtubereporting.googleapis.com/v1/media/CHANNEL/x?alt=media"));
        assert!(!allowed("http://youtubereporting.googleapis.com/v1/media/x"));
        assert!(!allowed("https://googleapis.com.example.org/x"));
        assert!(!allowed("https://evilgoogleapis.com/x"));
    }
}
