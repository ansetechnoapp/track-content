//! Centre unifié « Connexions & Clés API » (14 services, 4 groupes métier).
//!
//! Aucun secret n'est dupliqué ni exposé en clair : les statuts sont agrégés
//! depuis les stores Windows Keyring canoniques existants et seules des formes
//! masquées (`4…4`) sont retournées.

pub mod guides;
pub mod oauth_clients;
pub mod oauth_flows;
#[cfg(test)]
mod tests;

use crate::creators_radar::keyring_store as youtube_store;
use crate::editing_studio::asset_vault::{VaultPaths, VaultSettings, keyring as vault_keyring};
use crate::editing_studio::cloud_stt::keyring as stt_keyring;
use crate::editing_studio::frame_studio::{creative_cloud, ephemeral_media};
use crate::editing_studio::voice_studio::keyring_store::mask_api_key;
use crate::google_drive;
use crate::storage::Database;
use crate::workspace_hub::store::WorkspaceHubStore;
use serde_json::{Value, json};

const KEYRING_SERVICE: &str = "TrackContentDesktop";

pub fn active_account_id() -> String {
    WorkspaceHubStore::open()
        .ok()
        .and_then(|hub| hub.bootstrap_summary().ok())
        .map(|summary| summary.active_account.account_id)
        .filter(|id| !id.trim().is_empty())
        .unwrap_or_else(|| "default".to_owned())
}

#[cfg(windows)]
fn read_sites_keyring_masked(account: &str) -> (bool, &'static str, Option<String>) {
    match keyring::Entry::new(KEYRING_SERVICE, account).and_then(|entry| entry.get_password()) {
        Ok(value) if !value.trim().is_empty() => (true, "keyring", Some(mask_api_key(value.trim()))),
        _ => (false, "none", None),
    }
}

#[cfg(not(windows))]
fn read_sites_keyring_masked(_account: &str) -> (bool, &'static str, Option<String>) {
    (false, "none", None)
}

/// Détermine si Cloudflare est configuré (Workers AI ou jeton Index Edge).
pub fn cloudflare_configured(workers: bool, edge: bool) -> bool {
    workers || edge
}

/// Construit une carte service normalisée à partir d'un guide et d'un état d'auth (fonction pure).
pub fn build_service_status_entry(
    guide: &guides::ServiceGuide,
    configured: bool,
    auth_mode: &str,
    source: &str,
    masked_hint: Option<String>,
    extra: Value,
) -> Value {
    json!({
        "id": guide.id,
        "label": guide.label,
        "category": guide.category.id(),
        "categoryLabel": guide.category_label,
        "usedBy": guide.used_by,
        "authModes": guide.auth_modes,
        "zeroCostNote": guide.zero_cost_note,
        "sharedNote": guide.shared_note,
        "configured": configured,
        "authMode": auth_mode,
        "source": source,
        "maskedHint": masked_hint,
        "extra": extra,
        "hasOAuthSetupGuide": guide.oauth_setup_guide.is_some(),
        "guideUrl": guide.guide.url,
    })
}

/// Carte d'un connecteur créatif, d'après sa sonde déjà masquée (fonction pure).
pub fn creative_status_entry(guide: &guides::ServiceGuide, probe: &Value) -> Value {
    let configured = probe["configured"].as_bool().unwrap_or(false);
    build_service_status_entry(
        guide,
        configured,
        if configured { "api_key" } else { "none" },
        probe["source"].as_str().unwrap_or("none"),
        probe["maskedHint"].as_str().map(str::to_owned),
        json!({ "keyStored": probe["stored"].as_bool().unwrap_or(configured) }),
    )
}

/// Agrège l'état des 14 services du logiciel (0 appel réseau, 0 secret brut).
pub fn connections_status() -> Result<Value, String> {
    let drive_cfg = Database::open()
        .ok()
        .and_then(|db| google_drive::load_config(&db).ok())
        .unwrap_or_default();
    let drive_token = google_drive::oauth::has_saved_oauth_token();
    let drive_client_id = drive_cfg.api_v3_client_id.trim().to_owned();
    let google_client_configured = !drive_client_id.is_empty();
    let drive_secret_present = google_drive::oauth::has_saved_client_secret();

    let account_id = active_account_id();
    let yt_oauth = youtube_store::has_youtube_oauth_token(&account_id);
    let yt_key = youtube_store::load_youtube_api_key(&account_id)
        .ok()
        .flatten();

    let stt_probes = stt_keyring::probe_providers(None, 0);
    let vault_creds = vault_keyring::resolve_credentials();
    let vault_probes = vault_keyring::build_provider_probes(&vault_creds);
    let vault_settings = VaultPaths::desktop()
        .map(|paths| VaultSettings::load(&paths))
        .unwrap_or_default();
    let oauth_clients = oauth_clients::load_oauth_clients();

    let (pexels_ok, pexels_src, pexels_hint) = read_sites_keyring_masked("pexels-api-key");
    let (pixabay_ok, pixabay_src, pixabay_hint) = read_sites_keyring_masked("pixabay-api-key");

    let mut services = Vec::with_capacity(guides::ALL_SERVICE_GUIDES.len());
    let mut configured_count = 0usize;

    for guide in guides::ALL_SERVICE_GUIDES {
        let entry = match guide.id {
            "google_drive" => {
                let configured = drive_token;
                let mode = if drive_token { "oauth2_pkce" } else { "none" };
                let src = if drive_token { "keyring" } else { "none" };
                let hint = (drive_token && google_client_configured)
                    .then(|| format!("Client ID {}", mask_api_key(&drive_client_id)));
                build_service_status_entry(
                    guide,
                    configured,
                    mode,
                    src,
                    hint,
                    json!({
                        "clientConfigured": google_client_configured,
                        "clientSecretPresent": drive_secret_present,
                        "backend": drive_cfg.backend.cli_value(),
                    }),
                )
            }
            "youtube" => {
                let configured = yt_oauth || yt_key.is_some();
                let (mode, src, hint) = if yt_oauth {
                    ("oauth2_pkce", "keyring", Some("OAuth Google".to_owned()))
                } else if let Some(ref key) = yt_key {
                    ("api_key", "keyring", Some(mask_api_key(key)))
                } else {
                    ("none", "none", None)
                };
                build_service_status_entry(
                    guide,
                    configured,
                    mode,
                    src,
                    hint,
                    json!({
                        "accountId": account_id,
                        "oauthConfigured": yt_oauth,
                        "apiKeyConfigured": yt_key.is_some(),
                        "googleClientConfigured": google_client_configured,
                    }),
                )
            }
            "google_flow" => build_service_status_entry(
                guide,
                false,
                "cef_session",
                "cef",
                None,
                json!({}),
            ),
            "gemini" | "groq" => {
                let probe = stt_probes.iter().find(|p| p.id == guide.id);
                let configured = probe.is_some_and(|p| p.configured);
                build_service_status_entry(
                    guide,
                    configured,
                    if configured { "api_key" } else { "none" },
                    probe.map_or("none", |p| p.source.as_str()),
                    probe.and_then(|p| p.masked_hint.clone()),
                    json!({
                        "model": probe.map_or("", |p| p.model.as_str()),
                        "zdrCompatible": probe.is_some_and(|p| p.zdr_compatible),
                    }),
                )
            }
            "cloudflare" => {
                let probe = stt_probes.iter().find(|p| p.id == "cloudflare");
                let edge_probe = vault_probes.iter().find(|p| p.id == "edge");
                let workers_configured = probe.is_some_and(|p| p.configured);
                let edge_configured = edge_probe.is_some_and(|p| p.configured);
                let configured = cloudflare_configured(workers_configured, edge_configured);
                let masked_hint = probe
                    .and_then(|p| p.masked_hint.clone())
                    .or_else(|| edge_probe.and_then(|p| p.masked_hint.clone()));
                build_service_status_entry(
                    guide,
                    configured,
                    if configured { "api_key" } else { "none" },
                    if workers_configured {
                        probe.map_or("none", |p| p.source.as_str())
                    } else {
                        edge_probe.map_or("none", |p| p.source.as_str())
                    },
                    masked_hint,
                    json!({
                        "workersConfigured": workers_configured,
                        "edgeUrl": vault_settings.edge_index_url,
                        "edgeTokenConfigured": edge_configured,
                        "edgeMaskedHint": edge_probe.and_then(|p| p.masked_hint.clone()),
                    }),
                )
            }
            "poof" => creative_status_entry(guide, &creative_cloud::probe_poof_status()),
            "cloudinary" => {
                creative_status_entry(guide, &ephemeral_media::probe_cloudinary_status())
            }
            "imagekit" => creative_status_entry(guide, &ephemeral_media::probe_imagekit_status()),
            "hf" | "github" | "b2" => {
                let probe = vault_probes.iter().find(|p| p.id == guide.id);
                let configured = probe.is_some_and(|p| p.configured);
                let cur_hint = probe.and_then(|p| p.masked_hint.as_deref());
                let (client_id, auth_mode) = match guide.id {
                    "github" => (
                        oauth_clients.github_client_id.as_deref(),
                        oauth_clients::effective_vault_auth_mode(
                            configured,
                            oauth_clients.github_auth_mode.as_deref(),
                            oauth_clients.github_oauth_hint.as_deref(),
                            cur_hint,
                        ),
                    ),
                    "hf" => (
                        oauth_clients.huggingface_client_id.as_deref(),
                        oauth_clients::effective_vault_auth_mode(
                            configured,
                            oauth_clients.huggingface_auth_mode.as_deref(),
                            oauth_clients.huggingface_oauth_hint.as_deref(),
                            cur_hint,
                        ),
                    ),
                    _ => (None, if configured { "api_key" } else { "none" }),
                };
                build_service_status_entry(
                    guide,
                    configured,
                    auth_mode,
                    probe.map_or("none", |p| p.source.as_str()),
                    probe.and_then(|p| p.masked_hint.clone()),
                    json!({
                        "oauthClientConfigured": client_id.is_some(),
                        "oauthClientIdHint": client_id.map(mask_api_key),
                    }),
                )
            }
            "pexels" => build_service_status_entry(
                guide,
                pexels_ok,
                if pexels_ok { "api_key" } else { "none" },
                pexels_src,
                pexels_hint.clone(),
                json!({}),
            ),
            "pixabay" => build_service_status_entry(
                guide,
                pixabay_ok,
                if pixabay_ok { "api_key" } else { "none" },
                pixabay_src,
                pixabay_hint.clone(),
                json!({}),
            ),
            _ => continue,
        };
        if entry["configured"].as_bool().unwrap_or(false) {
            configured_count += 1;
        }
        services.push(entry);
    }

    Ok(json!({
        "ok": true,
        "totalCount": services.len(),
        "configuredCount": configured_count,
        "googleClientConfigured": google_client_configured,
        "oauthClients": {
            "githubConfigured": oauth_clients.github_client_id.is_some(),
            "githubHint": oauth_clients.github_client_id.as_deref().map(mask_api_key),
            "huggingfaceConfigured": oauth_clients.huggingface_client_id.is_some(),
            "huggingfaceHint": oauth_clients.huggingface_client_id.as_deref().map(mask_api_key),
        },
        "services": services,
    }))
}

pub fn get_guide(service_id: &str) -> Result<Value, String> {
    let trimmed = service_id.trim();
    let guide = guides::find_guide(trimmed)
        .ok_or_else(|| format!("Service inconnu : « {trimmed} »."))?;
    serde_json::to_value(guide)
        .map(|value| json!({ "ok": true, "service": value }))
        .map_err(|error| format!("Sérialisation du guide impossible : {error}"))
}

pub fn open_guide_url(service_id: &str, target: Option<&str>) -> Result<Value, String> {
    let resolved_target = target
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("guide");
    let url = guides::whitelist_guide_url_for_target(service_id, resolved_target)?;
    google_drive::oauth::open_in_system_browser(url)?;
    Ok(json!({
        "ok": true,
        "service": service_id.trim(),
        "target": resolved_target,
        "openedUrl": url,
    }))
}

pub fn oauth_client_set(
    provider: &str,
    client_id: Option<&str>,
    delete: bool,
) -> Result<Value, String> {
    let path = oauth_clients::clients_registry_path()?;
    let registry = oauth_clients::set_oauth_client_at(&path, provider, client_id, delete)?;
    Ok(json!({
        "ok": true,
        "provider": provider.trim(),
        "githubConfigured": registry.github_client_id.is_some(),
        "huggingfaceConfigured": registry.huggingface_client_id.is_some(),
    }))
}

pub fn oauth_start(provider: &str) -> Result<Value, String> {
    match provider.trim() {
        "google_drive" => {
            let db = Database::open()?;
            let cfg = google_drive::load_config(&db)?;
            let message = google_drive::connect_api_v3_interactive(&cfg)?;
            Ok(json!({
                "ok": true,
                "mode": "oauth2_pkce",
                "provider": "google_drive",
                "status": "connected",
                "message": message,
            }))
        }
        "youtube" => {
            let db = Database::open()?;
            let cfg = google_drive::load_config(&db)?;
            let secret = google_drive::oauth::load_client_secret()?;
            let account_id = active_account_id();
            oauth_flows::connect_youtube_oauth(
                &account_id,
                &cfg.api_v3_client_id,
                secret.as_deref(),
            )?;
            Ok(json!({
                "ok": true,
                "mode": "oauth2_pkce",
                "provider": "youtube",
                "status": "connected",
                "accountId": account_id,
            }))
        }
        "github" => {
            let clients = oauth_clients::load_oauth_clients();
            let client_id = clients.github_client_id.ok_or_else(|| {
                "Renseignez d'abord le Client ID de votre OAuth App GitHub (Device Flow activé)."
                    .to_owned()
            })?;
            oauth_flows::start_github_device_flow(&client_id)
        }
        "hf" => {
            let clients = oauth_clients::load_oauth_clients();
            let client_id = clients.huggingface_client_id.ok_or_else(|| {
                "Renseignez d'abord le Client ID de votre OAuth App Hugging Face publique."
                    .to_owned()
            })?;
            oauth_flows::connect_huggingface_oauth(&client_id)
        }
        other => Err(format!(
            "Fournisseur OAuth inconnu : « {other} » (attendu : google_drive, youtube, github ou hf)."
        )),
    }
}

pub fn oauth_poll(provider: &str, session_id: &str) -> Result<Value, String> {
    match provider.trim() {
        "github" => oauth_flows::poll_github_device_flow(session_id),
        other => Err(format!(
            "Le sondage OAuth ne s'applique qu'à github (reçu : « {other} »)."
        )),
    }
}

pub fn oauth_disconnect(provider: &str) -> Result<Value, String> {
    match oauth_flows::validate_oauth_provider_for_disconnect(provider)? {
        "google_drive" => {
            google_drive::disconnect_api_v3()?;
            Ok(json!({ "ok": true, "provider": "google_drive", "status": "disconnected" }))
        }
        "youtube" => {
            let account_id = active_account_id();
            youtube_store::delete_youtube_oauth_token(&account_id)
                .map_err(|error| error.message)?;
            Ok(json!({ "ok": true, "provider": "youtube", "status": "disconnected" }))
        }
        "github" => {
            vault_keyring::delete_provider(
                crate::editing_studio::asset_vault::VaultProvider::Github,
            )?;
            let _ = oauth_clients::clear_oauth_auth_mode_at(
                &oauth_clients::clients_registry_path()?,
                "github",
            );
            Ok(json!({ "ok": true, "provider": "github", "status": "disconnected" }))
        }
        "hf" => {
            vault_keyring::delete_provider(
                crate::editing_studio::asset_vault::VaultProvider::HuggingFace,
            )?;
            let _ = oauth_clients::clear_oauth_auth_mode_at(
                &oauth_clients::clients_registry_path()?,
                "hf",
            );
            Ok(json!({ "ok": true, "provider": "hf", "status": "disconnected" }))
        }
        _ => unreachable!(),
    }
}
