//! Clés du Coffre (Hugging Face, GitHub, Backblaze B2, Index Edge) dans Windows Keyring.
//!
//! Même service que Voice Studio et `cloud_stt` (`TrackContentDesktop`). [`VaultCredentials`]
//! n'implémente ni `Debug` ni `Serialize` : aucun secret brut ne peut finir dans un journal.

use std::collections::HashMap;

use serde::Serialize;

use super::VaultProvider;
use crate::editing_studio::voice_studio::keyring_store::mask_api_key;

const KEYRING_SERVICE: &str = "TrackContentDesktop";

/// Un secret : son entrée Keyring, ses variables de repli et sa règle de validation.
pub(crate) struct SecretSlot {
    pub(crate) entry: &'static str,
    pub(crate) env: &'static [&'static str],
    pub(crate) validate: fn(&str) -> Result<String, String>,
}

impl SecretSlot {
    pub(crate) fn resolve(&self) -> Option<(String, &'static str)> {
        resolve_slot(self, &HashMap::new()).or_else(|| resolve_slot(self, &read_windows_user_env()))
    }

    pub(crate) fn save(&self, raw: &str) -> Result<(), String> {
        write_entry(self.entry, &(self.validate)(raw)?)
    }

    pub(crate) fn delete(&self) -> Result<(), String> {
        delete_entry(self.entry)
    }
}

const HF_TOKEN: SecretSlot = SecretSlot {
    entry: "hf-token:default",
    env: &["HF_TOKEN"],
    validate: validate_hf_token,
};
const GH_TOKEN: SecretSlot = SecretSlot {
    entry: "gh-token:default",
    env: &["GITHUB_TOKEN", "GH_TOKEN"],
    validate: validate_github_token,
};
const EDGE_TOKEN: SecretSlot = SecretSlot {
    entry: "edge-token:default",
    env: &["TC_EDGE_INDEX_TOKEN"],
    validate: validate_edge_token,
};
const B2_KEY_ID: SecretSlot = SecretSlot {
    entry: "b2-key-id:default",
    env: &["B2_KEY_ID"],
    validate: validate_b2_key_id,
};
const B2_APP_KEY: SecretSlot = SecretSlot {
    entry: "b2-app-key:default",
    env: &["B2_APP_KEY"],
    validate: validate_b2_app_key,
};
const B2_BUCKET_ID: SecretSlot = SecretSlot {
    entry: "b2-bucket-id:default",
    env: &["B2_BUCKET_ID"],
    validate: validate_b2_bucket_id,
};
const B2_BACKUP_ENCRYPTION_KEY: SecretSlot = SecretSlot {
    entry: "b2-backup-key:default",
    env: &["B2_BACKUP_ENCRYPTION_KEY"],
    validate: validate_b2_backup_key_hex,
};

pub struct B2Credentials {
    pub key_id: String,
    pub app_key: String,
    pub bucket_id: String,
}

/// Secrets résolus, avec leur provenance.
#[derive(Default)]
pub struct VaultCredentials {
    pub hf_token: Option<(String, &'static str)>,
    pub github_token: Option<(String, &'static str)>,
    pub b2: Option<(B2Credentials, &'static str)>,
    pub edge_token: Option<(String, &'static str)>,
}

impl VaultCredentials {
    /// Remplace tout secret connu par sa forme masquée.
    pub fn redact(&self, message: &str) -> String {
        let mut secrets: Vec<&str> = Vec::new();
        secrets.extend(self.hf_token.iter().map(|(value, _)| value.as_str()));
        secrets.extend(self.github_token.iter().map(|(value, _)| value.as_str()));
        secrets.extend(self.edge_token.iter().map(|(value, _)| value.as_str()));
        if let Some((b2, _)) = &self.b2 {
            secrets.extend([b2.app_key.as_str(), b2.key_id.as_str()]);
        }
        secrets.iter().fold(message.to_owned(), |text, secret| {
            text.replace(secret, &mask_api_key(secret))
        })
    }
}

/// Statut affichable d'un fournisseur : jamais de secret brut.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultProviderProbe {
    pub id: String,
    pub label: String,
    pub configured: bool,
    pub source: String,
    pub masked_hint: Option<String>,
}

pub(crate) fn validate_ascii_secret(
    raw: &str,
    label: &str,
    range: std::ops::RangeInclusive<usize>,
) -> Result<String, String> {
    let trimmed = raw.trim();
    if !trimmed.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(format!(
            "{label} doit être ASCII et ne contenir aucun espace."
        ));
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

fn validate_alphanumeric(raw: &str, label: &str) -> Result<String, String> {
    let value = validate_ascii_secret(raw, label, 8..=64)?;
    if value.bytes().all(|b| b.is_ascii_alphanumeric()) {
        Ok(value)
    } else {
        Err(format!("{label} doit être alphanumérique."))
    }
}

pub fn validate_hf_token(raw: &str) -> Result<String, String> {
    validate_ascii_secret(raw, "Le jeton Hugging Face", 16..=200)
}

pub fn validate_github_token(raw: &str) -> Result<String, String> {
    validate_ascii_secret(raw, "Le jeton GitHub", 16..=400)
}

pub fn validate_edge_token(raw: &str) -> Result<String, String> {
    validate_ascii_secret(raw, "Le jeton de l'Index Edge", 16..=200)
}

pub fn validate_b2_key_id(raw: &str) -> Result<String, String> {
    validate_alphanumeric(raw, "Le keyID Backblaze B2")
}

pub fn validate_b2_app_key(raw: &str) -> Result<String, String> {
    validate_ascii_secret(raw, "L'applicationKey Backblaze B2", 16..=128)
}

/// L'identifiant du bucket entre dans une URL.
pub fn validate_b2_bucket_id(raw: &str) -> Result<String, String> {
    validate_alphanumeric(raw, "Le bucketId Backblaze B2")
}

/// Valide une clé de chiffrement client 256 bits encodée en 64 caractères hexadécimaux.
pub fn validate_b2_backup_key_hex(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.len() != 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(
            "La clé de chiffrement B2 doit contenir exactement 64 caractères hexadécimaux (256 bits)."
                .to_owned(),
        );
    }
    Ok(trimmed.to_ascii_lowercase())
}

/// Décode une clé de chiffrement client B2 validée en 32 octets bruts.
pub fn decode_b2_backup_key(raw: &str) -> Result<[u8; 32], String> {
    let normalized = validate_b2_backup_key_hex(raw)?;
    let bytes = normalized.as_bytes();
    let mut key = [0u8; 32];
    for (idx, chunk) in bytes.chunks_exact(2).enumerate() {
        let pair = std::str::from_utf8(chunk)
            .map_err(|_| "Clé hexadécimale B2 invalide.".to_owned())?;
        key[idx] = u8::from_str_radix(pair, 16)
            .map_err(|_| "Clé hexadécimale B2 invalide.".to_owned())?;
    }
    Ok(key)
}

pub fn resolve_b2_backup_key() -> Option<(String, &'static str)> {
    B2_BACKUP_ENCRYPTION_KEY.resolve()
}

pub fn save_b2_backup_key(raw: &str) -> Result<(), String> {
    B2_BACKUP_ENCRYPTION_KEY.save(raw)
}

pub fn delete_b2_backup_key() -> Result<(), String> {
    B2_BACKUP_ENCRYPTION_KEY.delete()
}

#[cfg(windows)]
fn credential_entry(entry_name: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(KEYRING_SERVICE, entry_name).map_err(|error| {
        format!("Gestionnaire d'informations d'identification Windows indisponible : {error}")
    })
}

#[cfg(windows)]
fn read_entry(entry_name: &str) -> Option<String> {
    credential_entry(entry_name).ok()?.get_password().ok()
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

/// Variables utilisateur persistantes (`HKCU\Environment`), lues en une seule fois.
#[cfg(windows)]
fn read_windows_user_env() -> HashMap<String, String> {
    let Ok(output) = crate::system_command::background_command("reg")
        .args(["query", r"HKCU\Environment"])
        .output()
    else {
        return HashMap::new();
    };
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let (name, _kind, value) = (parts.next()?, parts.next()?, parts.next()?);
            Some((name.to_owned(), value.to_owned()))
        })
        .collect()
}

#[cfg(not(windows))]
fn read_windows_user_env() -> HashMap<String, String> {
    HashMap::new()
}

fn resolve_slot(
    slot: &SecretSlot,
    user_env: &HashMap<String, String>,
) -> Option<(String, &'static str)> {
    let valid = |raw: String| (slot.validate)(&raw).ok();
    if let Some(value) = read_entry(slot.entry).and_then(valid) {
        return Some((value, "keyring"));
    }
    if let Some(value) = slot
        .env
        .iter()
        .find_map(|name| std::env::var(name).ok().and_then(valid))
    {
        return Some((value, "env_process"));
    }
    slot.env
        .iter()
        .find_map(|name| user_env.get(*name).cloned().and_then(valid))
        .map(|value| (value, "env_user"))
}

pub fn resolve_credentials() -> VaultCredentials {
    let user_env = read_windows_user_env();
    let resolve = |slot: &SecretSlot| resolve_slot(slot, &user_env);
    let b2 = match (
        resolve(&B2_KEY_ID),
        resolve(&B2_APP_KEY),
        resolve(&B2_BUCKET_ID),
    ) {
        (Some((key_id, _)), Some((app_key, source)), Some((bucket_id, _))) => Some((
            B2Credentials {
                key_id,
                app_key,
                bucket_id,
            },
            source,
        )),
        _ => None,
    };
    VaultCredentials {
        hf_token: resolve(&HF_TOKEN),
        github_token: resolve(&GH_TOKEN),
        b2,
        edge_token: resolve(&EDGE_TOKEN),
    }
}

/// Valeurs proposées par l'utilisateur pour un fournisseur.
#[derive(Default)]
pub struct SecretInput<'a> {
    pub token: Option<&'a str>,
    pub key_id: Option<&'a str>,
    pub app_key: Option<&'a str>,
    pub bucket_id: Option<&'a str>,
}

/// Valide tout avant la première écriture : une saisie refusée ne modifie rien.
fn plan_secret_writes(
    provider: VaultProvider,
    input: &SecretInput<'_>,
) -> Result<Vec<(&'static SecretSlot, String)>, String> {
    let candidates: Vec<(&'static SecretSlot, Option<&str>)> = match provider {
        VaultProvider::HuggingFace => vec![(&HF_TOKEN, input.token)],
        VaultProvider::Github => vec![(&GH_TOKEN, input.token)],
        VaultProvider::EdgeIndex => vec![(&EDGE_TOKEN, input.token)],
        VaultProvider::BackblazeB2 => vec![
            (&B2_KEY_ID, input.key_id),
            (&B2_APP_KEY, input.app_key),
            (&B2_BUCKET_ID, input.bucket_id),
        ],
    };
    let mut writes = Vec::new();
    for (slot, raw) in candidates {
        if let Some(raw) = raw {
            writes.push((slot, (slot.validate)(raw)?));
        }
    }
    if writes.is_empty() {
        return Err(match provider {
            VaultProvider::BackblazeB2 => {
                "Backblaze B2 attend keyId, appKey et bucketId.".to_owned()
            }
            _ => format!("{} attend un jeton (token).", provider.label()),
        });
    }
    Ok(writes)
}

pub fn check_secret_input(provider: VaultProvider, input: &SecretInput<'_>) -> Result<(), String> {
    plan_secret_writes(provider, input).map(|_| ())
}

pub fn save_provider(provider: VaultProvider, input: &SecretInput<'_>) -> Result<(), String> {
    for (slot, value) in plan_secret_writes(provider, input)? {
        write_entry(slot.entry, &value)?;
    }
    Ok(())
}

pub fn delete_provider(provider: VaultProvider) -> Result<(), String> {
    let slots: &[&SecretSlot] = match provider {
        VaultProvider::HuggingFace => &[&HF_TOKEN],
        VaultProvider::Github => &[&GH_TOKEN],
        VaultProvider::EdgeIndex => &[&EDGE_TOKEN],
        VaultProvider::BackblazeB2 => &[&B2_KEY_ID, &B2_APP_KEY, &B2_BUCKET_ID],
    };
    slots.iter().try_for_each(|slot| delete_entry(slot.entry))
}

/// Statuts masqués des fournisseurs (fonction pure).
pub fn build_provider_probes(credentials: &VaultCredentials) -> Vec<VaultProviderProbe> {
    VaultProvider::ALL
        .into_iter()
        .map(|provider| {
            let resolved = match provider {
                VaultProvider::HuggingFace => credentials
                    .hf_token
                    .as_ref()
                    .map(|(value, source)| (value.as_str(), *source)),
                VaultProvider::Github => credentials
                    .github_token
                    .as_ref()
                    .map(|(value, source)| (value.as_str(), *source)),
                VaultProvider::EdgeIndex => credentials
                    .edge_token
                    .as_ref()
                    .map(|(value, source)| (value.as_str(), *source)),
                VaultProvider::BackblazeB2 => credentials
                    .b2
                    .as_ref()
                    .map(|(b2, source)| (b2.app_key.as_str(), *source)),
            };
            VaultProviderProbe {
                id: provider.id().to_owned(),
                label: provider.label().to_owned(),
                configured: resolved.is_some(),
                source: resolved.map_or("none", |(_, source)| source).to_owned(),
                masked_hint: resolved.map(|(secret, _)| mask_api_key(secret)),
            }
        })
        .collect()
}

#[cfg(test)]
mod b2_backup_key_tests {
    use super::*;

    #[test]
    fn b2_backup_encryption_key_validates_and_decodes_32_bytes() {
        let hex_key = "00112233445566778899AABBCCDDEEFF0123456789abcdef0123456789abcdef";
        let normalized = validate_b2_backup_key_hex(hex_key).expect("valid 256-bit hex key");
        assert_eq!(normalized.len(), 64);
        let decoded = decode_b2_backup_key(hex_key).expect("decode 32 bytes");
        assert_eq!(decoded[0], 0x00);
        assert_eq!(decoded[1], 0x11);
        assert_eq!(decoded[15], 0xff);
        assert_eq!(decoded[31], 0xef);

        assert!(validate_b2_backup_key_hex("short").is_err());
        assert!(validate_b2_backup_key_hex(&"z".repeat(64)).is_err());
    }
}
