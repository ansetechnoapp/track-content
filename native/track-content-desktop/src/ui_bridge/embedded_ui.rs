include!(concat!(env!("OUT_DIR"), "/embedded_ui_v2.rs"));

use std::fs;
use std::path::Path;

pub(crate) fn asset(rel_path: &str) -> Option<&'static [u8]> {
    let rel_path = rel_path.trim_start_matches('/');
    if rel_path.is_empty()
        || rel_path.contains("..")
        || rel_path.contains(':')
        || rel_path.contains('\\')
    {
        return None;
    }
    EMBEDDED_UI_ASSETS
        .iter()
        .find(|(path, _)| *path == rel_path)
        .map(|(_, bytes)| *bytes)
}

pub(crate) fn index_html() -> &'static [u8] {
    asset("index.html").unwrap_or_default()
}

pub(crate) fn cache_control_for_asset(rel_path: &str) -> &'static str {
    if rel_path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    }
}

pub(super) fn read_safe_dist_asset(root: &Path, rel: &str) -> Option<Vec<u8>> {
    if rel.is_empty() || rel.contains("..") || rel.contains(':') || rel.contains('\\') {
        return None;
    }
    let canonical_root = root.canonicalize().ok()?;
    let candidate = canonical_root.join(rel).canonicalize().ok()?;
    if !candidate.starts_with(&canonical_root) || !candidate.is_file() {
        return None;
    }
    fs::read(candidate).ok()
}

pub(super) fn content_type_for_path(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".js") || lower.ends_with(".mjs") {
        "application/javascript; charset=utf-8"
    } else if lower.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".json") {
        "application/json; charset=utf-8"
    } else if lower.ends_with(".woff2") {
        "font/woff2"
    } else if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".mp4") || lower.ends_with(".m4v") {
        "video/mp4"
    } else if lower.ends_with(".mov") {
        "video/quicktime"
    } else if lower.ends_with(".mkv") {
        "video/x-matroska"
    } else if lower.ends_with(".avi") {
        "video/x-msvideo"
    } else if lower.ends_with(".webm") {
        "video/webm"
    } else if lower.ends_with(".mp3") {
        "audio/mpeg"
    } else if lower.ends_with(".wav") {
        "audio/wav"
    } else if lower.ends_with(".m4a") || lower.ends_with(".aac") {
        "audio/mp4"
    } else if lower.ends_with(".ogg") || lower.ends_with(".opus") {
        "audio/ogg"
    } else if lower.ends_with(".flac") {
        "audio/flac"
    } else {
        "application/octet-stream"
    }
}

#[cfg(test)]
pub(super) fn javascript_asset_path(html: &str) -> String {
    for attribute in ["src=\"", "href=\""] {
        let mut remaining = html;
        while let Some((_, after_attribute)) = remaining.split_once(attribute) {
            let Some((value, after_value)) = after_attribute.split_once('"') else {
                break;
            };
            let normalized = value.strip_prefix("./").unwrap_or(value);
            let normalized = normalized.strip_prefix('/').unwrap_or(normalized);
            if normalized.starts_with("assets/") && normalized.ends_with(".js") {
                return format!("/{normalized}");
            }
            remaining = after_value;
        }
    }
    EMBEDDED_UI_ASSETS
        .iter()
        .find(|(path, bytes)| {
            path.starts_with("assets/") && path.ends_with(".js") && !bytes.is_empty()
        })
        .map(|(path, _)| format!("/{path}"))
        .expect("embedded JavaScript asset")
}

#[cfg(test)]
mod tests {
    use super::{EMBEDDED_UI_ASSETS, asset, cache_control_for_asset, index_html};

    #[test]
    fn embedded_index_html_is_non_empty_and_all_referenced_assets_exist() {
        let html = std::str::from_utf8(index_html()).expect("embedded index.html must be UTF-8");
        assert!(!html.is_empty(), "embedded index.html must not be empty");

        let mut references = Vec::new();
        for attribute in ["src=\"", "href=\""] {
            let mut remaining = html;
            while let Some((_, after_attribute)) = remaining.split_once(attribute) {
                let Some((value, after_value)) = after_attribute.split_once('"') else {
                    break;
                };
                let normalized = value.strip_prefix("./").unwrap_or(value);
                let normalized = normalized.strip_prefix('/').unwrap_or(normalized);
                if normalized.starts_with("assets/") {
                    references.push(normalized);
                }
                remaining = after_value;
            }
        }

        for reference in references {
            let bytes = asset(reference)
                .unwrap_or_else(|| panic!("Referenced embedded asset is missing: {reference}"));
            assert!(!bytes.is_empty(), "Referenced asset is empty: {reference}");
        }
        assert!(
            EMBEDDED_UI_ASSETS
                .iter()
                .any(|(path, bytes)| path.ends_with(".js") && !bytes.is_empty()),
            "At least one JavaScript file must be embedded"
        );
    }

    #[test]
    fn embedded_ui_rejects_traversal_and_handles_leading_slash() {
        assert!(asset("../Cargo.toml").is_none());
        assert!(asset("assets\\foo.js").is_none());
        assert!(asset("/index.html").is_some());
        assert!(cache_control_for_asset("assets/app-123.js").contains("immutable"));
    }
}
