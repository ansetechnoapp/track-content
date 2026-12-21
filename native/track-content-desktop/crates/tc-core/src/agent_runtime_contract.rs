pub const PROTOCOL: &str = "track-content-desktop-live";
pub const SESSION_TTL_MS: i64 = 5_000;
pub const STUDIO_PREVIEW_RANGE_UNSPECIFIED_US: i64 = -1;
pub const STUDIO_PREVIEW_AUTO_DURATION_US: i64 = 180_000_000;
pub const STUDIO_PREVIEW_AUTO_THRESHOLD_US: i64 = 600_000_000;
pub const STUDIO_PREVIEW_MAX_RANGE_US: i64 = 180_000_000;

pub fn validate_id(value: &str, name: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > 160
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._:-".contains(&byte))
    {
        return Err(format!(
            "{name} doit contenir 1 à 160 caractères ASCII (lettres, chiffres, . _ : -)."
        ));
    }
    Ok(())
}
