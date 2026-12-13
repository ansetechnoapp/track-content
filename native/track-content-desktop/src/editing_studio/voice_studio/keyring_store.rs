//! Stockage sécurisé de la clé API Google AI Studio (Free Tier 0 €) par compte.
//!
//! Service Windows Keyring : `TrackContentDesktop`, entrée `gemini-api-key:{account_id}`.
//! La clé brute ne transite jamais par SQLite, RPC, CLI ou journaux.

use super::{VoiceError, VoiceErrorKind, VoiceResult};
use serde::Serialize;

const KEYRING_SERVICE: &str = "TrackContentDesktop";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiKeyStatus {
    pub configured: bool,
    pub source: &'static str,
    pub masked_hint: Option<String>,
}

pub(crate) fn entry_name(account_id: &str) -> String {
    format!("gemini-api-key:{account_id}")
}

pub fn validate_api_key(key: &str) -> VoiceResult<String> {
    let trimmed = key.trim();
    let len = trimmed.chars().count();
    if !(20..=128).contains(&len) {
        return Err(VoiceError::invalid(
            "La clé API Google AI Studio doit contenir entre 20 et 128 caractères.",
        ));
    }
    if !trimmed.is_ascii() || trimmed.chars().any(char::is_whitespace) {
        return Err(VoiceError::invalid(
            "La clé API Google AI Studio doit être ASCII et ne contenir aucun espace.",
        ));
    }
    Ok(trimmed.to_owned())
}

pub fn mask_api_key(key: &str) -> String {
    let trimmed = key.trim();
    if trimmed.len() <= 8 {
        return "****".to_owned();
    }
    let prefix = &trimmed[..4];
    let suffix = &trimmed[trimmed.len() - 4..];
    format!("{prefix}…{suffix}")
}

#[cfg(windows)]
fn credential_entry(account_id: &str) -> VoiceResult<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, &entry_name(account_id)).map_err(|error| {
        VoiceError::new(
            "keyring_error",
            format!("Gestionnaire d'informations d'identification Windows indisponible : {error}"),
            VoiceErrorKind::KeyringError,
        )
    })
}

#[cfg(windows)]
pub fn load_keyring_key(account_id: &str) -> VoiceResult<Option<String>> {
    match credential_entry(account_id)?.get_password() {
        Ok(value) if !value.trim().is_empty() => Ok(Some(value.trim().to_owned())),
        Ok(_) => Ok(None),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(VoiceError::new(
            "keyring_error",
            format!("Lecture de la clé Gemini impossible : {error}"),
            VoiceErrorKind::KeyringError,
        )),
    }
}

#[cfg(not(windows))]
pub fn load_keyring_key(_account_id: &str) -> VoiceResult<Option<String>> {
    Ok(None)
}

#[cfg(windows)]
pub fn save_gemini_api_key(account_id: &str, key: &str) -> VoiceResult<GeminiKeyStatus> {
    let validated = validate_api_key(key)?;
    credential_entry(account_id)?
        .set_password(&validated)
        .map_err(|error| {
            VoiceError::new(
                "keyring_error",
                format!("Enregistrement de la clé Gemini impossible : {error}"),
                VoiceErrorKind::KeyringError,
            )
        })?;
    Ok(GeminiKeyStatus {
        configured: true,
        source: "keyring",
        masked_hint: Some(mask_api_key(&validated)),
    })
}

#[cfg(not(windows))]
pub fn save_gemini_api_key(_account_id: &str, _key: &str) -> VoiceResult<GeminiKeyStatus> {
    Err(VoiceError::new(
        "keyring_error",
        "Le stockage Keyring Windows n'est disponible que sur Windows.",
        VoiceErrorKind::KeyringError,
    ))
}

#[cfg(windows)]
pub fn delete_gemini_api_key(account_id: &str) -> VoiceResult<()> {
    match credential_entry(account_id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(VoiceError::new(
            "keyring_error",
            format!("Suppression de la clé Gemini impossible : {error}"),
            VoiceErrorKind::KeyringError,
        )),
    }
}

#[cfg(not(windows))]
pub fn delete_gemini_api_key(_account_id: &str) -> VoiceResult<()> {
    Ok(())
}

#[cfg(windows)]
fn read_windows_user_env_key() -> Option<String> {
    let output = super::system_command("reg")
        .args(["query", r"HKCU\Environment", "/v", "GEMINI_API_KEY"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines() {
        if line.contains("GEMINI_API_KEY")
            && let Some(val) = line.split_whitespace().last()
        {
            let trimmed = val.trim();
            if validate_api_key(trimmed).is_ok() {
                return Some(trimmed.to_owned());
            }
        }
    }
    None
}

#[cfg(not(windows))]
fn read_windows_user_env_key() -> Option<String> {
    None
}

/// Résout la clé Gemini par priorité :
/// 1. Keyring Windows (`keyring`)
/// 2. Variable d'environnement du processus (`env_process`)
/// 3. Variable utilisateur Windows HKCU\Environment (`env_user`)
pub fn resolve_gemini_api_key(account_id: &str) -> Option<(String, &'static str)> {
    if let Ok(Some(key)) = load_keyring_key(account_id)
        && validate_api_key(&key).is_ok()
    {
        return Some((key, "keyring"));
    }
    if let Ok(env_key) = std::env::var("GEMINI_API_KEY")
        && let Ok(valid) = validate_api_key(&env_key)
    {
        return Some((valid, "env_process"));
    }
    if let Some(user_key) = read_windows_user_env_key() {
        return Some((user_key, "env_user"));
    }
    None
}

pub fn gemini_key_status(account_id: &str) -> GeminiKeyStatus {
    match resolve_gemini_api_key(account_id) {
        Some((key, source)) => GeminiKeyStatus {
            configured: true,
            source,
            masked_hint: Some(mask_api_key(&key)),
        },
        None => GeminiKeyStatus {
            configured: false,
            source: "none",
            masked_hint: None,
        },
    }
}
