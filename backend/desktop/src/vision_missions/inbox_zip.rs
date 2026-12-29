//! Décompression sécurisée bornée des archives `.zip` déposées dans `_vision_inbox`.
//!
//! Plafonds stricts : 50 entrées max, 5 Mo max par JSON, 50 Mo total max, `.json` uniquement,
//! zéro lien symbolique, zéro caractère nul, chemins d'archive jamais utilisés sur le disque.

use std::io::{Cursor, Read};

pub const MAX_INBOX_ZIP_ENTRIES: usize = 50;
pub const MAX_INBOX_JSON_BYTES: u64 = 5 * 1024 * 1024;
pub const MAX_INBOX_ZIP_TOTAL_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtractedInboxJson {
    pub label: String,
    pub content: String,
}

pub fn extract_json_entries_from_zip(zip_bytes: &[u8]) -> Result<Vec<ExtractedInboxJson>, String> {
    let reader = Cursor::new(zip_bytes);
    let mut archive = zip::ZipArchive::new(reader)
        .map_err(|error| format!("Archive ZIP `_vision_inbox` illisible : {error}"))?;
    if archive.len() > MAX_INBOX_ZIP_ENTRIES {
        return Err(format!(
            "Archive ZIP `_vision_inbox` trop grande ({} > {MAX_INBOX_ZIP_ENTRIES} entrées).",
            archive.len()
        ));
    }

    let mut total_read: u64 = 0;
    let mut out = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("Entrée ZIP illisible à l'index {index} : {error}"))?;
        let raw_name = entry
            .name()
            .map_err(|error| format!("Nom d'entrée ZIP illisible : {error}"))?
            .into_owned();
        if raw_name.contains('\0') {
            return Err("Chemin nul refusé dans l'archive ZIP.".to_owned());
        }
        if entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170000 == 0o120000)
        {
            return Err(format!("Lien symbolique refusé dans l'archive ZIP : {raw_name}."));
        }
        let Some(enclosed) = entry.enclosed_name() else {
            return Err(format!("Chemin dangereux refusé dans l'archive ZIP : {raw_name}."));
        };
        if entry.is_dir() {
            continue;
        }
        let file_name = enclosed
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_owned();
        if !file_name.to_ascii_lowercase().ends_with(".json") {
            continue;
        }

        let remaining_total = MAX_INBOX_ZIP_TOTAL_BYTES.saturating_sub(total_read);
        let entry_cap = MAX_INBOX_JSON_BYTES.min(remaining_total);
        let mut limited = (&mut entry).take(entry_cap.saturating_add(1));
        let mut buf = Vec::new();
        limited
            .read_to_end(&mut buf)
            .map_err(|error| format!("Lecture entrée ZIP `{file_name}` impossible : {error}"))?;
        let read_len = buf.len() as u64;
        if read_len > MAX_INBOX_JSON_BYTES {
            return Err(format!(
                "Entrée JSON `{file_name}` trop volumineuse (> 5 Mo)."
            ));
        }
        total_read = total_read.saturating_add(read_len);
        if total_read > MAX_INBOX_ZIP_TOTAL_BYTES {
            return Err("Archive ZIP trop volumineuse après décompression (> 50 Mo).".to_owned());
        }
        let text = String::from_utf8(buf).map_err(|error| {
            format!("Entrée JSON `{file_name}` non UTF-8 : {error}")
        })?;
        out.push(ExtractedInboxJson {
            label: file_name,
            content: text,
        });
    }
    Ok(out)
}
