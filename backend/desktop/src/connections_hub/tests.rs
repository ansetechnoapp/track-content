//! Tests unitaires 100 % hors-ligne pour `connections_hub` (0 réseau, 0 Keyring réel).

use super::guides::{
    ALL_SERVICE_GUIDES, find_guide, whitelist_guide_url, whitelist_guide_url_for_target,
};
use super::oauth_clients::{
    clear_oauth_auth_mode_at, effective_vault_auth_mode, load_oauth_clients_from,
    record_oauth_success_at, save_oauth_clients_to, set_oauth_client_at,
};
use super::oauth_flows::{
    DeviceSessionStore, GitHubPollOutcome, PKCE_LOOPBACK_TIMEOUT_SECS, YOUTUBE_READONLY_SCOPE,
    build_huggingface_authorize_url, build_youtube_authorize_url, parse_github_device_code_response,
    parse_github_device_poll_response, parse_http_json, parse_huggingface_token_response,
    validate_oauth_provider_for_disconnect,
};
use super::{build_service_status_entry, cloudflare_configured, creative_status_entry, get_guide};
use crate::editing_studio::frame_studio::ephemeral_media::ephemeral_probe;
use crate::creators_radar::youtube::{
    YouTubeAuth, build_youtube_api_request_parts, select_youtube_auth,
};
use serde_json::json;
use std::collections::HashSet;

#[test]
fn catalog_lists_all_14_services_with_unique_ids_and_valid_https_guides() {
    assert_eq!(ALL_SERVICE_GUIDES.len(), 14);
    let mut ids = HashSet::new();
    for entry in ALL_SERVICE_GUIDES {
        assert!(ids.insert(entry.id), "duplicate id: {}", entry.id);
        assert!(
            entry.guide.url.starts_with("https://"),
            "guide url must be https for {}",
            entry.id
        );
        assert!(!entry.used_by.is_empty(), "used_by empty for {}", entry.id);
        assert!(
            !entry.auth_modes.is_empty(),
            "auth_modes empty for {}",
            entry.id
        );
    }
}

#[test]
fn open_guide_lookup_accepts_known_services_and_rejects_unknown_or_urls() {
    for entry in ALL_SERVICE_GUIDES {
        assert_eq!(whitelist_guide_url(entry.id).unwrap(), entry.guide.url);
    }
    assert!(whitelist_guide_url("inconnu").is_err());
    assert!(whitelist_guide_url("").is_err());
    assert!(whitelist_guide_url("https://evil.example.com").is_err());
}

#[test]
fn oauth_client_registry_persists_validates_and_deletes_without_secrets() {
    let dir = std::env::temp_dir().join(format!("tc_conn_hub_{}", uuid::Uuid::new_v4().simple()));
    let path = dir.join("connections-oauth-clients.json");

    let saved = set_oauth_client_at(&path, "github", Some("Ov23liTestClientId123"), false).unwrap();
    assert_eq!(
        saved.github_client_id.as_deref(),
        Some("Ov23liTestClientId123")
    );
    let reloaded = load_oauth_clients_from(&path);
    assert_eq!(reloaded, saved);

    let saved_hf = set_oauth_client_at(&path, "hf", Some("hf-oauth-client-abc"), false).unwrap();
    assert_eq!(
        saved_hf.huggingface_client_id.as_deref(),
        Some("hf-oauth-client-abc")
    );

    assert!(set_oauth_client_at(&path, "github", Some("short"), false).is_err());
    assert!(set_oauth_client_at(&path, "github", Some("bad space id"), false).is_err());
    assert!(set_oauth_client_at(&path, "google_drive", Some("1234567890"), false).is_err());
    assert!(set_oauth_client_at(&path, "github", Some("Ov23liTestClientId123"), true).is_err());

    let raw = std::fs::read_to_string(&path).unwrap();
    assert!(!raw.contains("client_secret"));
    assert!(!raw.contains("access_token"));

    let deleted = set_oauth_client_at(&path, "github", None, true).unwrap();
    assert!(deleted.github_client_id.is_none());
    assert!(deleted.huggingface_client_id.is_some());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn github_device_code_parser_validates_https_github_uri_and_fields() {
    let ok = json!({
        "device_code": "secret-dev-code",
        "user_code": "ABCD-EFGH",
        "verification_uri": "https://github.com/login/device",
        "expires_in": 900,
        "interval": 5
    });
    let parsed = parse_github_device_code_response(&ok).unwrap();
    assert_eq!(parsed.user_code, "ABCD-EFGH");
    assert_eq!(parsed.expires_in, 900);
    assert_eq!(parsed.interval, 5);

    let evil = json!({
        "device_code": "secret-dev-code",
        "user_code": "ABCD-EFGH",
        "verification_uri": "https://phishing.example.com/login/device"
    });
    assert!(parse_github_device_code_response(&evil).is_err());

    let missing_user_code = json!({
        "device_code": "secret-dev-code",
        "verification_uri": "https://github.com/login/device"
    });
    assert!(parse_github_device_code_response(&missing_user_code).is_err());
}

#[test]
fn github_device_poll_parser_handles_pending_slow_down_expired_denied_and_token() {
    assert_eq!(
        parse_github_device_poll_response(&json!({ "error": "authorization_pending" })),
        GitHubPollOutcome::Pending
    );
    assert_eq!(
        parse_github_device_poll_response(&json!({ "error": "slow_down" })),
        GitHubPollOutcome::SlowDown
    );
    assert_eq!(
        parse_github_device_poll_response(&json!({ "error": "expired_token" })),
        GitHubPollOutcome::Expired
    );
    assert_eq!(
        parse_github_device_poll_response(&json!({ "error": "access_denied" })),
        GitHubPollOutcome::Denied
    );
    assert_eq!(
        parse_github_device_poll_response(&json!({ "access_token": "gho_1234567890" })),
        GitHubPollOutcome::Connected {
            access_token: "gho_1234567890".to_owned()
        }
    );
}

#[test]
fn github_device_session_store_never_exposes_device_code_and_expires_old_sessions() {
    let mut store = DeviceSessionStore::default();
    let start = parse_github_device_code_response(&json!({
        "device_code": "super-secret-device-code-999",
        "user_code": "1234-5678",
        "verification_uri": "https://github.com/login/device",
        "expires_in": 60,
        "interval": 5
    }))
    .unwrap();
    let public_payload = store.insert("Ov23liClientId".to_owned(), &start, 1_000);
    let serialized = public_payload.to_string();
    assert!(!serialized.contains("device_code"));
    assert!(!serialized.contains("super-secret-device-code-999"));
    let sid = public_payload["sessionId"].as_str().unwrap().to_owned();
    assert!(store.get_active(&sid, 2_000).is_some());
    assert_eq!(store.bump_interval(&sid), 10);
    assert!(store.get_active(&sid, 62_000).is_none());
    assert_eq!(store.len(), 0);
}

#[test]
fn huggingface_pkce_authorize_url_uses_s256_and_read_repos_scope() {
    let url = build_huggingface_authorize_url(
        "hf-client-id-123",
        "http://127.0.0.1:4567/oauth2/callback",
        "state-xyz",
        "challenge-abc",
    )
    .unwrap();
    assert!(url.starts_with("https://huggingface.co/oauth/authorize?"));
    assert!(url.contains("code_challenge_method=S256"));
    assert!(url.contains("read-repos"));
    assert!(url.contains("openid"));
    assert!(url.contains("profile"));
}

#[test]
fn huggingface_token_response_parser_extracts_access_token_and_rejects_errors() {
    let ok = json!({ "access_token": "hf_abc123token" });
    assert_eq!(
        parse_huggingface_token_response(&ok).unwrap(),
        "hf_abc123token"
    );
    assert!(parse_huggingface_token_response(&json!({ "error": "invalid_grant" })).is_err());
    assert!(parse_huggingface_token_response(&json!({})).is_err());
}

#[test]
fn youtube_pkce_authorize_url_requests_youtube_readonly_scope_only() {
    let url = build_youtube_authorize_url(
        "google-desktop-id.apps.googleusercontent.com",
        "http://127.0.0.1:9001/oauth2/callback",
        "state-yt",
        "challenge-yt",
    )
    .unwrap();
    assert!(url.contains("code_challenge_method=S256"));
    let encoded_scope = YOUTUBE_READONLY_SCOPE
        .replace(':', "%3A")
        .replace('/', "%2F");
    assert!(url.contains(&format!("scope={encoded_scope}")));
    assert!(!url.contains("auth%2Fdrive"));
}

#[test]
fn youtube_auth_prefers_oauth_bearer_header_and_falls_back_to_api_key() {
    let bearer = YouTubeAuth::OAuthBearer("ya29.test-token".to_owned());
    let (url_b, auth_b) = build_youtube_api_request_parts(&bearer, "videos?part=snippet&id=abc");
    assert!(!url_b.contains("key="));
    assert_eq!(auth_b.as_deref(), Some("Bearer ya29.test-token"));

    let key = YouTubeAuth::ApiKey("AIzaTestKey123456".to_owned());
    let (url_k, auth_k) = build_youtube_api_request_parts(&key, "videos?part=snippet&id=abc");
    assert!(url_k.contains("&key=AIzaTestKey123456"));
    assert!(auth_k.is_none());
}

#[test]
fn connections_status_payload_masks_all_secrets_and_counts_services() {
    let guide = find_guide("groq").unwrap();
    let entry = build_service_status_entry(
        guide,
        true,
        "api_key",
        "keyring",
        Some("gsk_…1234".to_owned()),
        json!({}),
    );
    assert_eq!(entry["id"], "groq");
    assert_eq!(entry["configured"], true);
    assert_eq!(entry["maskedHint"], "gsk_…1234");
    assert_eq!(entry["category"], "ai_media");
    assert_eq!(ALL_SERVICE_GUIDES.len(), 14);
}

#[test]
fn oauth_disconnect_validator_accepts_only_oauth_providers() {
    for valid in ["google_drive", "youtube", "github", "hf"] {
        assert_eq!(
            validate_oauth_provider_for_disconnect(valid).unwrap(),
            valid
        );
    }
    for invalid in ["groq", "b2", "poof", "cloudinary", "imagekit", "pexels", "pixabay", "google_flow", ""] {
        assert!(validate_oauth_provider_for_disconnect(invalid).is_err());
    }
}

#[test]
fn guide_response_contains_ordered_steps_and_zero_cost_note_for_every_service() {
    for entry in ALL_SERVICE_GUIDES {
        let payload = get_guide(entry.id).unwrap();
        assert_eq!(payload["ok"], true);
        let steps = payload["service"]["guide"]["steps"].as_array().unwrap();
        assert!(
            (3..=5).contains(&steps.len()),
            "service {} should have 3..=5 steps",
            entry.id
        );
        let zero = payload["service"]["zeroCostNote"].as_str().unwrap();
        assert!(zero.contains("0 €"), "missing 0 € note for {}", entry.id);
    }
}

#[test]
fn creators_radar_youtube_request_builder_supports_bearer_without_query_key() {
    let auth = YouTubeAuth::OAuthBearer("oauth-bearer-xyz".to_owned());
    let (url, header) = build_youtube_api_request_parts(&auth, "channels?part=snippet");
    assert_eq!(
        url,
        "https://www.googleapis.com/youtube/v3/channels?part=snippet"
    );
    assert!(!url.contains("key="));
    assert_eq!(header.as_deref(), Some("Bearer oauth-bearer-xyz"));
}

#[test]
fn guide_target_resolves_device_and_oauth_setup_urls_strictly() {
    assert_eq!(
        whitelist_guide_url_for_target("github", "device").unwrap(),
        "https://github.com/login/device"
    );
    assert_eq!(
        whitelist_guide_url_for_target("github", "oauth_setup").unwrap(),
        "https://github.com/settings/developers"
    );
    assert_eq!(
        whitelist_guide_url_for_target("hf", "oauth_setup").unwrap(),
        "https://huggingface.co/settings/applications"
    );
    assert!(whitelist_guide_url_for_target("groq", "oauth_setup").is_err());
    assert!(whitelist_guide_url_for_target("hf", "device").is_err());
    assert!(whitelist_guide_url_for_target("github", "bogus").is_err());
    let groq_url = find_guide("groq").unwrap().guide.url;
    assert_eq!(
        whitelist_guide_url_for_target("groq", "guide").unwrap(),
        groq_url
    );
    assert_eq!(whitelist_guide_url_for_target("groq", "").unwrap(), groq_url);
}

#[test]
fn cloudflare_counts_as_configured_with_workers_or_edge_token() {
    assert!(!cloudflare_configured(false, false));
    assert!(cloudflare_configured(true, false));
    assert!(cloudflare_configured(false, true));
    assert!(cloudflare_configured(true, true));
}

#[test]
fn client_id_removal_preserves_recorded_oauth_auth_mode() {
    let dir = std::env::temp_dir().join(format!("tc_conn_hub_{}", uuid::Uuid::new_v4().simple()));
    let path = dir.join("connections-oauth-clients.json");
    set_oauth_client_at(&path, "github", Some("Ov23liClientIdKeep"), false).unwrap();
    record_oauth_success_at(&path, "github", "oauth2_device", "gho_…1234").unwrap();
    let updated = set_oauth_client_at(&path, "github", None, true).unwrap();
    assert!(updated.github_client_id.is_none());
    assert_eq!(updated.github_auth_mode.as_deref(), Some("oauth2_device"));
    assert_eq!(updated.github_oauth_hint.as_deref(), Some("gho_…1234"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn oauth_auth_mode_is_recorded_reset_and_matched_against_current_token_hint() {
    let dir = std::env::temp_dir().join(format!("tc_conn_hub_{}", uuid::Uuid::new_v4().simple()));
    let path = dir.join("connections-oauth-clients.json");
    let rec = record_oauth_success_at(&path, "hf", "oauth2_pkce", "hf_…abcd").unwrap();
    assert_eq!(
        effective_vault_auth_mode(
            true,
            rec.huggingface_auth_mode.as_deref(),
            rec.huggingface_oauth_hint.as_deref(),
            Some("hf_…abcd"),
        ),
        "oauth2_pkce"
    );
    assert_eq!(
        effective_vault_auth_mode(
            true,
            rec.huggingface_auth_mode.as_deref(),
            rec.huggingface_oauth_hint.as_deref(),
            Some("hf_…9999"),
        ),
        "api_key"
    );
    assert_eq!(
        effective_vault_auth_mode(
            false,
            rec.huggingface_auth_mode.as_deref(),
            rec.huggingface_oauth_hint.as_deref(),
            Some("hf_…abcd"),
        ),
        "none"
    );
    let cleared = clear_oauth_auth_mode_at(&path, "hf").unwrap();
    assert_eq!(
        effective_vault_auth_mode(
            true,
            cleared.huggingface_auth_mode.as_deref(),
            cleared.huggingface_oauth_hint.as_deref(),
            Some("hf_…abcd"),
        ),
        "api_key"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn http_json_reader_rejects_non_success_status_with_provider_error() {
    let err_400 = parse_http_json(
        400,
        r#"{"error":"invalid_grant","error_description":"bad code"}"#,
        "Hugging Face",
    )
    .unwrap_err();
    assert!(err_400.contains("400") && err_400.contains("bad code"));

    let err_502 = parse_http_json(502, "<html>bad gateway</html>", "GitHub").unwrap_err();
    assert!(err_502.contains("HTTP 502"));

    assert_eq!(parse_http_json(200, r#"{"a":1}"#, "GitHub").unwrap()["a"], 1);
    assert!(parse_http_json(200, "not-json", "GitHub").is_err());
}

#[test]
fn save_oauth_clients_uses_unique_tmp_and_leaves_no_tmp_file() {
    let dir = std::env::temp_dir().join(format!("tc_conn_hub_{}", uuid::Uuid::new_v4().simple()));
    let path = dir.join("connections-oauth-clients.json");
    let reg = super::oauth_clients::OAuthClientRegistry {
        github_client_id: Some("Ov23liFirstId".to_owned()),
        ..Default::default()
    };
    save_oauth_clients_to(&path, &reg).unwrap();
    save_oauth_clients_to(&path, &reg).unwrap();
    let leftovers: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|entry| entry.path().extension().and_then(|e| e.to_str()) == Some("tmp"))
        .collect();
    assert!(leftovers.is_empty(), "leftover tmp files: {leftovers:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pkce_loopback_timeout_is_below_ws_rpc_timeout() {
    assert_eq!(PKCE_LOOPBACK_TIMEOUT_SECS, 150);
    const {
        assert!(PKCE_LOOPBACK_TIMEOUT_SECS < 180);
    };
}

#[test]
fn youtube_auth_selection_errors_when_oauth_refresh_fails_without_api_key() {
    let err = select_youtube_auth(true, None, None).unwrap_err();
    assert_eq!(err.code, "youtube_oauth_expired");
    assert!(err.message.contains("Connexions & Clés API"));

    assert_eq!(
        select_youtube_auth(true, None, Some("AIzaFallback".to_owned())).unwrap(),
        Some(YouTubeAuth::ApiKey("AIzaFallback".to_owned()))
    );
    assert_eq!(
        select_youtube_auth(true, Some("ya29.new".to_owned()), None).unwrap(),
        Some(YouTubeAuth::OAuthBearer("ya29.new".to_owned()))
    );
    assert_eq!(select_youtube_auth(false, None, None).unwrap(), None);
}

#[test]
fn ephemeral_services_are_ai_media_cards_with_masked_and_erasable_keys() {
    for (id, host) in [
        ("cloudinary", "https://console.cloudinary.com/"),
        ("imagekit", "https://imagekit.io/"),
    ] {
        let guide = find_guide(id).unwrap();
        assert_eq!(guide.category.id(), "ai_media");
        assert!(whitelist_guide_url(id).unwrap().starts_with(host));
        assert!(whitelist_guide_url_for_target(id, "oauth_setup").is_err());

        let secret = "SECRET-factice-0123456789";
        let full = [Some((secret.to_owned(), "keyring")), Some((secret.to_owned(), "keyring"))];
        let entry = creative_status_entry(guide, &ephemeral_probe(id, guide.label, &full));
        assert_eq!(entry["configured"], true);
        assert_eq!(entry["authMode"], "api_key");
        assert!(!entry.to_string().contains(secret));

        // Saisie incomplète : pas « configuré », mais toujours effaçable.
        let partial = [Some((secret.to_owned(), "keyring")), None];
        let entry = creative_status_entry(guide, &ephemeral_probe(id, guide.label, &partial));
        assert_eq!(entry["configured"], false);
        assert_eq!(entry["maskedHint"], serde_json::Value::Null);
        assert_eq!(entry["extra"]["keyStored"], true);
    }
}

#[test]
fn request_schema_lists_exactly_the_catalog_services() {
    let schema: serde_json::Value = serde_json::from_str(include_str!(
        "../../schemas/connections-hub-request.v1.schema.json"
    ))
    .unwrap();
    let listed: HashSet<&str> = schema["properties"]["service"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|id| id.as_str())
        .collect();
    let catalog: HashSet<&str> = ALL_SERVICE_GUIDES.iter().map(|entry| entry.id).collect();
    assert_eq!(listed, catalog);
}
