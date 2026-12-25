//! Registre local non-secret des Client IDs OAuth publics (GitHub & Hugging Face)
//! et mémorisation du mode d'authentification OAuth (via hint masqué uniquement).

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const CLIENTS_FILE_NAME: &str = "connections-oauth-clients.json";

/// Registre non-secret des `client_id` OAuth publics et du mode OAuth constaté.
/// Les champs `*_oauth_hint` ne stockent que la forme masquée `4…4` déjà exposée par le statut.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct OAuthClientRegistry {
    pub github_client_id: Option<String>,
    pub huggingface_client_id: Option<String>,
    pub github_auth_mode: Option<String>,
    pub github_oauth_hint: Option<String>,
    pub huggingface_auth_mode: Option<String>,
    pub huggingface_oauth_hint: Option<String>,
}

pub fn validate_oauth_client_id(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if !(6..=160).contains(&trimmed.len()) {
        return Err("Le Client ID OAuth doit contenir entre 6 et 160 caractères.".to_owned());
    }
    if !trimmed.is_ascii()
        || trimmed
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
    {
        return Err(
            "Le Client ID OAuth doit être ASCII imprimable sans espace ni caractère de contrôle."
                .to_owned(),
        );
    }
    Ok(trimmed.to_owned())
}

pub fn clients_registry_path() -> Result<PathBuf, String> {
    Ok(crate::desktop_data::root()?.join(CLIENTS_FILE_NAME))
}

pub fn load_oauth_clients_from(path: &Path) -> OAuthClientRegistry {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_oauth_clients_to(path: &Path, registry: &OAuthClientRegistry) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Impossible de créer le dossier de configuration : {error}"))?;
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(CLIENTS_FILE_NAME);
    let tmp = path.with_file_name(format!("{file_name}.{}.tmp", uuid::Uuid::new_v4().simple()));
    let json = serde_json::to_string_pretty(registry)
        .map_err(|error| format!("Sérialisation du registre OAuth impossible : {error}"))?;
    fs::write(&tmp, json)
        .map_err(|error| format!("Écriture temporaire du registre OAuth impossible : {error}"))?;
    if let Err(error) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!(
            "Remplacement atomique du registre OAuth impossible : {error}"
        ));
    }
    Ok(())
}

pub fn set_oauth_client_at(
    path: &Path,
    provider: &str,
    client_id: Option<&str>,
    delete: bool,
) -> Result<OAuthClientRegistry, String> {
    let mut registry = load_oauth_clients_from(path);
    let normalized = match (client_id, delete) {
        (Some(_), true) => {
            return Err("Choisissez entre enregistrer un Client ID ou le supprimer.".to_owned());
        }
        (None, true) => None,
        (Some(raw), false) => Some(validate_oauth_client_id(raw)?),
        (None, false) => {
            return Err("Renseignez --client-id <id> ou --delete.".to_owned());
        }
    };
    match provider.trim() {
        "github" => registry.github_client_id = normalized,
        "hf" => registry.huggingface_client_id = normalized,
        other => {
            return Err(format!(
                "Fournisseur invalide pour client_id : « {other} » (attendu : github ou hf). Pour Google Drive/YouTube, importez client_secret_*.json."
            ));
        }
    }
    save_oauth_clients_to(path, &registry)?;
    Ok(registry)
}

/// Mémorise le succès d'un flux OAuth (GitHub Device Flow ou HF PKCE) via son hint masqué.
pub fn record_oauth_success_at(
    path: &Path,
    provider: &str,
    mode: &str,
    masked_hint: &str,
) -> Result<OAuthClientRegistry, String> {
    let mut registry = load_oauth_clients_from(path);
    match provider.trim() {
        "github" => {
            registry.github_auth_mode = Some(mode.to_owned());
            registry.github_oauth_hint = Some(masked_hint.to_owned());
        }
        "hf" => {
            registry.huggingface_auth_mode = Some(mode.to_owned());
            registry.huggingface_oauth_hint = Some(masked_hint.to_owned());
        }
        other => {
            return Err(format!(
                "Fournisseur OAuth non pris en charge pour la mémorisation : « {other} »."
            ));
        }
    }
    save_oauth_clients_to(path, &registry)?;
    Ok(registry)
}

/// Réinitialise le mode OAuth mémorisé lors d'une déconnexion ou suppression de jeton.
pub fn clear_oauth_auth_mode_at(
    path: &Path,
    provider: &str,
) -> Result<OAuthClientRegistry, String> {
    let mut registry = load_oauth_clients_from(path);
    match provider.trim() {
        "github" => {
            registry.github_auth_mode = None;
            registry.github_oauth_hint = None;
        }
        "hf" => {
            registry.huggingface_auth_mode = None;
            registry.huggingface_oauth_hint = None;
        }
        other => {
            return Err(format!(
                "Fournisseur OAuth non pris en charge pour la réinitialisation : « {other} »."
            ));
        }
    }
    save_oauth_clients_to(path, &registry)?;
    Ok(registry)
}

/// Détermine le mode d'authentification effectif (fonction pure).
/// Si le hint du jeton actuel diffère du hint OAuth mémorisé (ex. PAT saisi ailleurs),
/// on retombe automatiquement sur `"api_key"`.
pub fn effective_vault_auth_mode(
    configured: bool,
    recorded_mode: Option<&str>,
    recorded_hint: Option<&str>,
    current_hint: Option<&str>,
) -> &'static str {
    if !configured {
        return "none";
    }
    if let (Some(mode), Some(saved_hint), Some(cur_hint)) =
        (recorded_mode, recorded_hint, current_hint)
        && saved_hint == cur_hint
    {
        match mode {
            "oauth2_device" => return "oauth2_device",
            "oauth2_pkce" => return "oauth2_pkce",
            _ => {}
        }
    }
    "api_key"
}

pub fn load_oauth_clients() -> OAuthClientRegistry {
    clients_registry_path()
        .map(|path| load_oauth_clients_from(&path))
        .unwrap_or_default()
}
