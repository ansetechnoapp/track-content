//! Stockage sécurisé de la clé YouTube Data API v3, isolée par compte.
//!
//! La clé ne transite jamais par SQLite ni par un journal : elle vit dans le
//! Gestionnaire d'informations d'identification Windows sous le service
//! `TrackContentDesktop`, avec une entrée `youtube-api-v3:{account_id}`.

use super::{RadarError, RadarResult};
use crate::google_drive::oauth::OAuthTokenSet;

const KEYRING_SERVICE: &str = "TrackContentDesktop";

pub(crate) fn entry_name(account_id: &str) -> String {
    format!("youtube-api-v3:{account_id}")
}

pub(crate) fn oauth_entry_name(account_id: &str) -> String {
    format!("youtube-oauth:{account_id}")
}

/// Valide une clé API avant enregistrement (non vide, ASCII, sans espace).
pub(crate) fn validate_api_key(key: &str) -> RadarResult<String> {
    let trimmed = key.trim();
    let length = trimmed.chars().count();
    if !(16..=128).contains(&length) {
        return Err(RadarError::new(
            "invalid_api_key",
            "La clé YouTube Data API v3 doit contenir entre 16 et 128 caractères.",
        ));
    }
    if !trimmed.is_ascii() || trimmed.chars().any(char::is_whitespace) {
        return Err(RadarError::new(
            "invalid_api_key",
            "La clé YouTube Data API v3 doit être ASCII et ne contenir aucun espace.",
        ));
    }
    Ok(trimmed.to_owned())
}

#[cfg(windows)]
fn credential_entry(account_id: &str) -> RadarResult<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, &entry_name(account_id)).map_err(|error| {
        RadarError::new(
            "keyring_error",
            format!("Gestionnaire d’informations d’identification Windows indisponible : {error}"),
        )
    })
}

pub fn has_youtube_api_key(account_id: &str) -> bool {
    matches!(load_youtube_api_key(account_id), Ok(Some(_)))
}

#[cfg(windows)]
pub fn load_youtube_api_key(account_id: &str) -> RadarResult<Option<String>> {
    match credential_entry(account_id)?.get_password() {
        Ok(value) if !value.trim().is_empty() => Ok(Some(value)),
        Ok(_) => Ok(None),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(RadarError::new(
            "keyring_error",
            format!("Lecture de la clé YouTube impossible depuis Windows : {error}"),
        )),
    }
}

#[cfg(not(windows))]
pub fn load_youtube_api_key(_account_id: &str) -> RadarResult<Option<String>> {
    Err(RadarError::new(
        "keyring_error",
        "Les clés YouTube sont stockées dans le Gestionnaire d’informations d’identification Windows; cette cible n’est pas Windows.",
    ))
}

#[cfg(windows)]
pub fn save_youtube_api_key(account_id: &str, key: &str) -> RadarResult<()> {
    let key = validate_api_key(key)?;
    credential_entry(account_id)?
        .set_password(&key)
        .map_err(|error| {
            RadarError::new(
                "keyring_error",
                format!("Enregistrement de la clé YouTube impossible dans Windows : {error}"),
            )
        })
}

#[cfg(not(windows))]
pub fn save_youtube_api_key(_account_id: &str, key: &str) -> RadarResult<()> {
    validate_api_key(key)?;
    Err(RadarError::new(
        "keyring_error",
        "La gestion des clés YouTube requiert Windows.",
    ))
}

#[cfg(windows)]
pub fn delete_youtube_api_key(account_id: &str) -> RadarResult<()> {
    match credential_entry(account_id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(RadarError::new(
            "keyring_error",
            format!("Suppression de la clé YouTube impossible dans Windows : {error}"),
        )),
    }
}

#[cfg(not(windows))]
pub fn delete_youtube_api_key(_account_id: &str) -> RadarResult<()> {
    Err(RadarError::new(
        "keyring_error",
        "La gestion des clés YouTube requiert Windows.",
    ))
}

#[cfg(windows)]
fn oauth_credential_entry(account_id: &str) -> RadarResult<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, &oauth_entry_name(account_id)).map_err(|error| {
        RadarError::new(
            "keyring_error",
            format!("Gestionnaire d’informations d’identification Windows indisponible : {error}"),
        )
    })
}

pub fn has_youtube_oauth_token(account_id: &str) -> bool {
    matches!(load_youtube_oauth_token(account_id), Ok(Some(_)))
}

#[cfg(windows)]
pub fn load_youtube_oauth_token(account_id: &str) -> RadarResult<Option<OAuthTokenSet>> {
    match oauth_credential_entry(account_id)?.get_password() {
        Ok(value) if !value.trim().is_empty() => serde_json::from_str::<OAuthTokenSet>(&value)
            .map(Some)
            .map_err(|error| {
                RadarError::new(
                    "keyring_error",
                    format!("Jeton OAuth YouTube corrompu dans le coffre Windows : {error}"),
                )
            }),
        Ok(_) => Ok(None),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(RadarError::new(
            "keyring_error",
            format!("Lecture du jeton OAuth YouTube impossible depuis Windows : {error}"),
        )),
    }
}

#[cfg(not(windows))]
pub fn load_youtube_oauth_token(_account_id: &str) -> RadarResult<Option<OAuthTokenSet>> {
    Ok(None)
}

#[cfg(windows)]
pub fn save_youtube_oauth_token(account_id: &str, tokens: &OAuthTokenSet) -> RadarResult<()> {
    let serialized = serde_json::to_string(tokens).map_err(|error| {
        RadarError::new(
            "serialization_error",
            format!("Sérialisation du jeton OAuth YouTube impossible : {error}"),
        )
    })?;
    oauth_credential_entry(account_id)?
        .set_password(&serialized)
        .map_err(|error| {
            RadarError::new(
                "keyring_error",
                format!("Enregistrement du jeton OAuth YouTube impossible dans Windows : {error}"),
            )
        })
}

#[cfg(not(windows))]
pub fn save_youtube_oauth_token(_account_id: &str, _tokens: &OAuthTokenSet) -> RadarResult<()> {
    Err(RadarError::new(
        "keyring_error",
        "La gestion des jetons OAuth YouTube requiert Windows.",
    ))
}

#[cfg(windows)]
pub fn delete_youtube_oauth_token(account_id: &str) -> RadarResult<()> {
    match oauth_credential_entry(account_id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(RadarError::new(
            "keyring_error",
            format!("Suppression du jeton OAuth YouTube impossible dans Windows : {error}"),
        )),
    }
}

#[cfg(not(windows))]
pub fn delete_youtube_oauth_token(_account_id: &str) -> RadarResult<()> {
    Err(RadarError::new(
        "keyring_error",
        "La gestion des jetons OAuth YouTube requiert Windows.",
    ))
}
