//! Coffre-fort des clés STT gratuites (Groq, Cloudflare) dans Windows Keyring.
//!
//! Même service que Voice Studio (`TrackContentDesktop`). La clé Gemini n'est jamais dupliquée :
//! elle est lue dans l'entrée de Voice Studio. Aucun secret brut ne sort de ce module autrement
//! que par [`CloudSttCredentials`], qui n'implémente ni `Debug` ni `Serialize`.

use serde::{Deserialize, Serialize};

use super::CloudSttProviderKind;
use super::quota::CloudSttQuotaStore;
use crate::editing_studio::voice_studio;
use crate::editing_studio::voice_studio::keyring_store as gemini_store;

const KEYRING_SERVICE: &str = "TrackContentDesktop";
const GROQ_KEY_ENTRY: &str = "groq-api-key:default";
const CF_ACCOUNT_ENTRY: &str = "cf-account-id:default";
const CF_TOKEN_ENTRY: &str = "cf-api-token:default";

/// Secrets prêts à l'emploi pour un connecteur.
pub enum CloudSttCredentials {
    Gemini { api_key: String },
    Groq { api_key: String },
    Cloudflare { account_id: String, api_token: String },
}

/// Statut affichable d'un fournisseur : jamais de secret brut.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudProviderProbe {
    pub id: String,
    pub label: String,
    pub configured: bool,
    pub source: String,
    pub masked_hint: Option<String>,
    pub zdr_compatible: bool,
    pub model: String,
    pub quota_remaining_hint: String,
    pub in_cooldown: bool,
}

fn validate_ascii_secret(
    raw: &str,
    label: &str,
    range: std::ops::RangeInclusive<usize>,
) -> Result<String, String> {
    let trimmed = raw.trim();
    if !trimmed.is_ascii()
        || trimmed
            .chars()
            .any(|c| c.is_ascii_whitespace() || c.is_ascii_control())
    {
        return Err(format!("{label} doit être ASCII et ne contenir aucun espace."));
    }
    if !range.contains(&trimmed.len()) {
        return Err(format!(
            "{label} doit contenir entre {} et {} caractères.",
            range.start(),
            range.end()
        ));
    }
    Ok(trimmed.to_owned())
}

pub fn validate_groq_api_key(raw: &str) -> Result<String, String> {
    validate_ascii_secret(raw, "La clé API Groq", 16..=200)
}

pub fn validate_cf_api_token(raw: &str) -> Result<String, String> {
    validate_ascii_secret(raw, "Le jeton API Cloudflare", 16..=200)
}

/// L'identifiant de compte entre dans une URL : uniquement des caractères alphanumériques.
pub fn validate_cf_account_id(raw: &str) -> Result<String, String> {
    let value = validate_ascii_secret(raw, "L'identifiant de compte Cloudflare", 16..=64)?;
    if value.chars().all(|c| c.is_ascii_alphanumeric()) {
        Ok(value)
    } else {
        Err("L'identifiant de compte Cloudflare doit être alphanumérique.".to_owned())
    }
}

#[cfg(windows)]
fn credential_entry(entry_name: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(KEYRING_SERVICE, entry_name).map_err(|error| {
        format!("Gestionnaire d'informations d'identification Windows indisponible : {error}")
    })
}

#[cfg(windows)]
fn read_entry(entry_name: &str) -> Option<String> {
    credential_entry(entry_name)
        .ok()?
        .get_password()
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

#[cfg(not(windows))]
fn read_entry(_entry_name: &str) -> Option<String> {
    None
}

#[cfg(windows)]
fn write_entry(entry_name: &str, value: &str) -> Result<(), String> {
    credential_entry(entry_name)?
        .set_password(value)
        .map_err(|error| format!("Enregistrement dans Windows Keyring impossible : {error}"))
}

#[cfg(not(windows))]
fn write_entry(_entry_name: &str, _value: &str) -> Result<(), String> {
    Err(format!(
        "Le stockage {KEYRING_SERVICE} n'est disponible que sur Windows."
    ))
}

#[cfg(windows)]
fn delete_entry(entry_name: &str) -> Result<(), String> {
    match credential_entry(entry_name)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(format!(
            "Suppression dans Windows Keyring impossible : {error}"
        )),
    }
}

#[cfg(not(windows))]
fn delete_entry(_entry_name: &str) -> Result<(), String> {
    Ok(())
}

/// Variable utilisateur persistante (`HKCU\Environment`), non héritée par un processus déjà lancé.
#[cfg(windows)]
fn read_windows_user_env(name: &str) -> Option<String> {
    let output = crate::system_command::background_command("reg")
        .args(["query", r"HKCU\Environment", "/v", name])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find(|line| line.split_whitespace().next() == Some(name))
        .and_then(|line| line.split_whitespace().last())
        .map(str::to_owned)
}

#[cfg(not(windows))]
fn read_windows_user_env(_name: &str) -> Option<String> {
    None
}

fn resolve_secret(
    entry_name: &str,
    env_name: &str,
    validate: fn(&str) -> Result<String, String>,
) -> Option<(String, &'static str)> {
    if let Some(value) = read_entry(entry_name).and_then(|raw| validate(&raw).ok()) {
        return Some((value, "keyring"));
    }
    if let Some(value) = std::env::var(env_name)
        .ok()
        .and_then(|raw| validate(&raw).ok())
    {
        return Some((value, "env_process"));
    }
    read_windows_user_env(env_name)
        .and_then(|raw| validate(&raw).ok())
        .map(|value| (value, "env_user"))
}

/// Voice Studio range la clé sous le compte actif (`acc_default` d'origine) : cette entrée passe
/// d'abord, puis l'entrée `default` et les variables d'environnement.
fn resolve_gemini() -> Option<(String, &'static str)> {
    let account_id = voice_studio::active_account_id();
    if let Ok(Some(key)) = gemini_store::load_keyring_key(&account_id)
        && gemini_store::validate_api_key(&key).is_ok()
    {
        return Some((key, "keyring"));
    }
    gemini_store::resolve_gemini_api_key("default")
}

fn resolve_with_source(
    kind: CloudSttProviderKind,
) -> Option<(CloudSttCredentials, &'static str)> {
    match kind {
        CloudSttProviderKind::GeminiTranscribe1 => resolve_gemini()
            .map(|(api_key, source)| (CloudSttCredentials::Gemini { api_key }, source)),
        CloudSttProviderKind::GroqWhisperTurbo => {
            resolve_secret(GROQ_KEY_ENTRY, "GROQ_API_KEY", validate_groq_api_key)
                .map(|(api_key, source)| (CloudSttCredentials::Groq { api_key }, source))
        }
        CloudSttProviderKind::CloudflareWhisperTurbo => {
            let (account_id, _) =
                resolve_secret(CF_ACCOUNT_ENTRY, "CF_ACCOUNT_ID", validate_cf_account_id)?;
            let (api_token, source) =
                resolve_secret(CF_TOKEN_ENTRY, "CF_API_TOKEN", validate_cf_api_token)?;
            Some((
                CloudSttCredentials::Cloudflare {
                    account_id,
                    api_token,
                },
                source,
            ))
        }
    }
}

pub fn resolve_credentials(kind: CloudSttProviderKind) -> Option<CloudSttCredentials> {
    resolve_with_source(kind).map(|(credentials, _)| credentials)
}

pub fn save_groq_api_key(raw: &str) -> Result<(), String> {
    write_entry(GROQ_KEY_ENTRY, &validate_groq_api_key(raw)?)
}

/// Les deux valeurs sont validées avant toute écriture. Une seule suffit si l'autre existe déjà.
pub fn save_cloudflare_credentials(
    account_id: Option<&str>,
    api_token: Option<&str>,
) -> Result<(), String> {
    let account_id = account_id.map(validate_cf_account_id).transpose()?;
    let api_token = api_token.map(validate_cf_api_token).transpose()?;
    if account_id.is_none()
        && resolve_secret(CF_ACCOUNT_ENTRY, "CF_ACCOUNT_ID", validate_cf_account_id).is_none()
    {
        return Err("Cloudflare exige aussi l'identifiant de compte (accountId).".to_owned());
    }
    if api_token.is_none()
        && resolve_secret(CF_TOKEN_ENTRY, "CF_API_TOKEN", validate_cf_api_token).is_none()
    {
        return Err("Cloudflare exige aussi le jeton API (apiKey).".to_owned());
    }
    if let Some(value) = account_id {
        write_entry(CF_ACCOUNT_ENTRY, &value)?;
    }
    if let Some(value) = api_token {
        write_entry(CF_TOKEN_ENTRY, &value)?;
    }
    Ok(())
}

pub fn delete_groq_api_key() -> Result<(), String> {
    delete_entry(GROQ_KEY_ENTRY)
}

pub fn delete_cloudflare_credentials() -> Result<(), String> {
    delete_entry(CF_ACCOUNT_ENTRY)?;
    delete_entry(CF_TOKEN_ENTRY)
}

/// Construit le statut masqué à partir d'identifiants déjà résolus (fonction pure).
pub fn build_provider_probe(
    kind: CloudSttProviderKind,
    resolved: Option<(&CloudSttCredentials, &'static str)>,
    quota: Option<&CloudSttQuotaStore>,
    now_epoch_sec: i64,
) -> CloudProviderProbe {
    let masked_hint = resolved.map(|(credentials, _)| {
        let secret = match credentials {
            CloudSttCredentials::Gemini { api_key } | CloudSttCredentials::Groq { api_key } => {
                api_key
            }
            CloudSttCredentials::Cloudflare { api_token, .. } => api_token,
        };
        gemini_store::mask_api_key(secret)
    });
    CloudProviderProbe {
        id: kind.engine_id().to_owned(),
        label: kind.label().to_owned(),
        configured: resolved.is_some(),
        source: resolved.map_or("none", |(_, source)| source).to_owned(),
        masked_hint,
        zdr_compatible: kind.zdr_compatible(),
        model: kind.free_model().to_owned(),
        quota_remaining_hint: quota.map_or_else(
            || "Compteur de quota local indisponible.".to_owned(),
            |store| store.remaining_hint(kind, now_epoch_sec),
        ),
        in_cooldown: quota.is_some_and(|store| store.in_cooldown(kind, now_epoch_sec)),
    }
}

pub fn probe_providers(
    quota: Option<&CloudSttQuotaStore>,
    now_epoch_sec: i64,
) -> Vec<CloudProviderProbe> {
    CloudSttProviderKind::ALL
        .into_iter()
        .map(|kind| {
            let resolved = resolve_with_source(kind);
            build_provider_probe(
                kind,
                resolved
                    .as_ref()
                    .map(|(credentials, source)| (credentials, *source)),
                quota,
                now_epoch_sec,
            )
        })
        .collect()
}
