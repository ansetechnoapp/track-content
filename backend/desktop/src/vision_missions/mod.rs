//! Moteur de missions de visionnage vidéo Cloud, inspiration multi-références
//! et contrôle anti-rapport creux (Lots V1 → V5).
//!
//! Tous les stores SQLite s'auto-initialisent sur la base globale via
//! `crate::storage::Database::open()` (ou `open_at` en tests) sans toucher
//! `storage/mod.rs` ni `google_drive/editing_bridge.rs`.

pub mod assembly;
pub mod batch_queue;
pub mod contract;
pub mod engine_gemini;
pub mod facts;
pub mod inbox_watcher;
pub mod inbox_zip;
pub mod niche_cache;
pub mod outbox;
pub mod policy;
pub mod preview;
pub mod quota;
pub mod rubric;
pub mod runner;
pub mod store;
pub mod validate;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_completion;
#[cfg(test)]
mod tests_wave2;

use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisionError {
    pub code: &'static str,
    pub message: String,
}

impl VisionError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new("invalid_params", message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new("not_found", message)
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new("conflict", message)
    }
}

impl std::fmt::Display for VisionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for VisionError {}

pub type VisionResult<T> = Result<T, VisionError>;

pub(crate) fn database_error(error: impl std::fmt::Display) -> VisionError {
    VisionError::new(
        "database_error",
        format!("Erreur SQLite vision_missions : {error}"),
    )
}

pub(crate) fn serialization_error(error: impl std::fmt::Display) -> VisionError {
    VisionError::new(
        "serialization_error",
        format!("Données vision_missions invalides : {error}"),
    )
}

/// Dossier des rapports : `<données Desktop>/vision-reports/<missionId>/<videoRef>/`.
pub fn default_reports_dir() -> Option<std::path::PathBuf> {
    crate::desktop_data::root()
        .ok()
        .map(|root| root.join("vision-reports"))
}

/// Refuse une action qui engage l'utilisateur tant que le compte est verrouillé par son PIN.
pub fn ensure_workspace_unlocked() -> VisionResult<()> {
    let locked = crate::workspace_hub::store::WorkspaceHubStore::open()
        .and_then(|hub| hub.bootstrap_summary())
        .map_err(|error| VisionError::new("workspace_error", error.message))?
        .locked;
    reject_if_locked(locked)
}

pub(crate) fn reject_if_locked(locked: bool) -> VisionResult<()> {
    if locked {
        return Err(VisionError::new(
            "account_locked",
            "Le compte est verrouillé : déverrouille-le avant de modifier Vision.",
        ));
    }
    Ok(())
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}
