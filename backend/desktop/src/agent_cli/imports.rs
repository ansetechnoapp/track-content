use super::print_json;
use crate::storage::Database;
use std::path::Path;

pub(super) fn preview_d1_import(source_path: &str) -> Result<(), String> {
    let database = Database::open()?;
    let preview = database.preview_d1_import(Path::new(source_path))?;
    print_json(&preview)
}

pub(super) fn apply_d1_import(source_path: &str, expected_fingerprint: &str) -> Result<(), String> {
    if expected_fingerprint.len() != 64
        || !expected_fingerprint
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(
            "Empreinte D1 invalide : indique les 64 caractères hexadécimaux retournés par import-d1-preview.".to_owned(),
        );
    }
    let mut database = Database::open()?;
    let report = database.apply_d1_import(Path::new(source_path), expected_fingerprint)?;
    print_json(&report)
}

pub(super) fn preview_browser_import(source_path: &str) -> Result<(), String> {
    let database = Database::open()?;
    let preview = database.preview_browser_import(Path::new(source_path))?;
    print_json(&preview)
}
