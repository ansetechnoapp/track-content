//! Politique de navigation/téléchargement des surfaces CEF, bypass Chrome Web Store
//! (.crx) et sanitisation des dossiers `--load-extension`.

use super::{STATE, current_surface_policy, emit, logical_page_id};
use crate::protocol::{Event, SurfacePolicy};
use cef::*;
use std::collections::HashSet;

pub(super) fn valid_url(url: &str) -> bool {
    url.len() <= 8192
        && (url == "about:blank"
            || url.starts_with("https://")
            || url.starts_with("http://")
            || matches!(
                url,
                "chrome://extensions/"
                    | "chrome://extensions"
                    | "chrome://bookmarks/"
                    | "chrome://bookmarks"
            ))
}

pub(super) fn valid_navigation_url(url: &str) -> bool {
    url != "about:blank" && valid_url(url)
}

/// Une page vierge n’est pas une destination, mais « + » et Ctrl+T doivent pouvoir
/// en ouvrir une, y compris pendant une session de capture (sans politique).
pub(super) fn page_creation_allowed(url: &str, policy: Option<&SurfacePolicy>) -> bool {
    url == crate::native_commands::NEW_PAGE_URL || navigation_allowed(url, policy)
}

pub(super) fn navigation_allowed(url: &str, policy: Option<&SurfacePolicy>) -> bool {
    let Some(policy) = policy else {
        return valid_navigation_url(url);
    };
    // Local surfaces use an inert blank document while their isolated page is
    // prepared. It has no network origin and must remain available even when
    // the surface policy intentionally allows no navigation origins.
    if url == "about:blank" {
        return true;
    }
    // Flow's manual browser uses an unrestricted HTTP(S) policy so the CEF
    // download handler can be installed. Preserve the safe browser pages that
    // were available before a policy was present; origin-scoped surfaces keep
    // their stricter HTTP(S)-only behavior.
    if policy.navigation_origins.is_none()
        && matches!(
            url,
            "chrome://extensions/"
                | "chrome://extensions"
                | "chrome://bookmarks/"
                | "chrome://bookmarks"
        )
    {
        return true;
    }
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return false;
    }
    let origin = parsed.origin().ascii_serialization();
    policy
        .navigation_origins
        .as_ref()
        .is_none_or(|origins| origins.iter().any(|allowed| allowed == &origin))
}

fn download_allowed(url: &str, policy: &SurfacePolicy) -> bool {
    if url.starts_with("data:") {
        return policy.allow_data_downloads;
    }
    if url.starts_with("blob:") {
        if !policy.allow_blob_downloads {
            return false;
        }
        let Ok(parsed) = url::Url::parse(url) else {
            return false;
        };
        let origin = parsed.origin().ascii_serialization();
        return policy
            .download_origins
            .as_ref()
            .is_none_or(|origins| origins.iter().any(|allowed| allowed == &origin));
    }
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return false;
    }
    let origin = parsed.origin().ascii_serialization();
    policy
        .download_origins
        .as_ref()
        .is_none_or(|origins| origins.iter().any(|allowed| allowed == &origin))
}

fn download_rejection_filename(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.path_segments()?.next_back().map(str::to_owned))
        .filter(|filename| !filename.is_empty())
        .map(|filename| filename.chars().take(160).collect())
        .unwrap_or_else(|| "export".to_owned())
}

fn download_blocked_event(url: &str, policy: &SurfacePolicy) -> Option<Event> {
    (!surface_can_download(url, policy)).then(|| Event::DownloadRejected {
        filename: download_rejection_filename(url),
    })
}

fn surface_can_download(url: &str, policy: &SurfacePolicy) -> bool {
    !policy.allowed_download_extensions.is_empty() && download_allowed(url, policy)
}

pub(super) fn validate_surface_policy(policy: &SurfacePolicy) -> Result<(), String> {
    if policy.filename_prefix.is_empty()
        || policy.filename_prefix.len() > 24
        || !policy
            .filename_prefix
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        || policy.allowed_download_extensions.len() > 64
    {
        return Err("Politique CEF locale invalide.".into());
    }
    for origin in policy
        .navigation_origins
        .iter()
        .flatten()
        .chain(policy.download_origins.iter().flatten())
    {
        let Ok(parsed) = url::Url::parse(origin) else {
            return Err("Origine autorisée CEF invalide.".into());
        };
        if !matches!(parsed.scheme(), "http" | "https")
            || !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.path() != "/"
            || parsed.query().is_some()
            || parsed.fragment().is_some()
            || parsed.origin().ascii_serialization() != *origin
        {
            return Err("Origine autorisée CEF invalide.".into());
        }
    }
    std::fs::create_dir_all(&policy.download_directory)
        .map_err(|error| format!("Dossier d’exports CEF local indisponible : {error}"))
}

fn surface_download_path(suggested: &str, policy: &SurfacePolicy) -> Option<std::path::PathBuf> {
    let filename = std::path::Path::new(suggested).file_name()?.to_str()?;
    let extension = std::path::Path::new(filename)
        .extension()?
        .to_str()?
        .to_ascii_lowercase();
    if !policy
        .allowed_download_extensions
        .iter()
        .any(|allowed| allowed.eq_ignore_ascii_case(&extension))
    {
        return None;
    }
    let stem = std::path::Path::new(filename)
        .file_stem()?
        .to_string_lossy();
    let safe_stem: String = stem
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '-'
            }
        })
        .take(72)
        .collect();
    Some(policy.download_directory.join(format!(
        "{}-{}-{}.{}",
        policy.filename_prefix,
        uuid::Uuid::new_v4().simple(),
        if safe_stem.is_empty() {
            "export"
        } else {
            &safe_stem
        },
        extension
    )))
}

struct BeforeDownloadDecision {
    return_value: i32,
    path: Option<std::path::PathBuf>,
}

fn before_download_decision(
    url: &str,
    suggested_name: &str,
    policy: &SurfacePolicy,
) -> BeforeDownloadDecision {
    let path = if surface_can_download(url, policy) {
        surface_download_path(suggested_name, policy)
    } else {
        None
    };
    BeforeDownloadDecision {
        // Consume rejected downloads. Returning false delegates to Chrome's
        // default handling and can expose its download shelf.
        return_value: 1,
        path,
    }
}

const MAX_SHARED_EXTENSIONS: usize = 32;

fn strip_windows_verbatim_prefix(path: &std::path::Path) -> std::path::PathBuf {
    let raw = path.to_string_lossy();
    if let Some(stripped) = raw.strip_prefix(r"\\?\UNC\") {
        std::path::PathBuf::from(format!(r"\\{stripped}"))
    } else if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        std::path::PathBuf::from(stripped)
    } else {
        path.to_path_buf()
    }
}

pub(super) fn sanitize_load_extension_dirs(dirs: &[std::path::PathBuf]) -> Option<String> {
    let mut seen = HashSet::new();
    let mut valid = Vec::new();
    for dir in dirs {
        if valid.len() >= MAX_SHARED_EXTENSIONS {
            break;
        }
        let Ok(meta) = std::fs::symlink_metadata(dir) else {
            continue;
        };
        if !meta.file_type().is_dir() {
            continue;
        }
        let Ok(canonical) = std::fs::canonicalize(dir) else {
            continue;
        };
        let manifest = canonical.join("manifest.json");
        let Ok(manifest_meta) = std::fs::symlink_metadata(&manifest) else {
            continue;
        };
        if !manifest_meta.file_type().is_file() {
            continue;
        }
        let display = strip_windows_verbatim_prefix(&canonical);
        let text = display.to_string_lossy();
        if text.is_empty() || text.contains(',') {
            eprintln!("[cef-extensions] skipping extension directory (invalid or contains comma): {text}");
            continue;
        }
        let key = text.to_ascii_lowercase();
        if seen.insert(key) {
            valid.push(text.into_owned());
        }
    }
    (!valid.is_empty()).then(|| valid.join(","))
}

fn is_chrome_extension_download(
    url: &str,
    suggested_name: &str,
    mime_type: &str,
    policy: &SurfacePolicy,
) -> bool {
    if policy.navigation_origins.is_some() {
        return false;
    }
    if mime_type
        .trim()
        .eq_ignore_ascii_case("application/x-chrome-extension")
    {
        return true;
    }
    if suggested_name
        .trim()
        .to_ascii_lowercase()
        .ends_with(".crx")
    {
        return true;
    }
    if let Ok(parsed) = url::Url::parse(url)
        && parsed.scheme() == "https"
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && matches!(
            parsed.host_str(),
            Some("clients2.googleusercontent.com" | "clients2.google.com" | "chromewebstore.google.com")
        )
    {
        let path = parsed.path().to_ascii_lowercase();
        if path.contains("/crx") || path.ends_with(".crx") {
            return true;
        }
    }
    false
}

fn mark_managed_download(id: u32) {
    STATE.with(|state| {
        if let Some(state) = state.borrow_mut().as_mut() {
            state.managed_downloads.insert(id);
        }
    });
}

fn is_managed_download(id: u32) -> bool {
    STATE.with(|state| {
        state
            .borrow()
            .as_ref()
            .is_some_and(|state| state.managed_downloads.contains(&id))
    })
}

fn take_managed_download(id: u32) -> bool {
    STATE.with(|state| {
        state
            .borrow_mut()
            .as_mut()
            .is_some_and(|state| state.managed_downloads.remove(&id))
    })
}

wrap_request_handler! {
    pub struct SurfaceRequest;
    impl RequestHandler {
        fn on_before_browse(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _user_gesture: i32,
            _is_redirect: i32,
        ) -> i32 {
            let Some(frame) = frame else { return 0; };
            if frame.is_main() == 0 { return 0; }
            let Some(request) = request else { return 1; };
            let target = CefString::from(&request.url()).to_string();
            if current_surface_policy().as_ref().is_some_and(|policy| {
                !navigation_allowed(&target, Some(policy))
            }) {
                emit(Event::NavigationBlocked { target });
                1
            } else {
                0
            }
        }
    }
}

wrap_download_handler! {
    pub struct SurfaceDownloads;
    impl DownloadHandler {
        fn can_download(
            &self,
            _browser: Option<&mut Browser>,
            url: Option<&CefString>,
            _request_method: Option<&CefString>,
        ) -> i32 {
            let Some(policy) = current_surface_policy() else { return 0; };
            let Some(url) = url else { return 0; };
            let url_str = url.to_string();
            if is_chrome_extension_download(&url_str, "", "", &policy) {
                return 1;
            }
            if let Some(event) = download_blocked_event(&url_str, &policy) {
                emit(event);
                0
            } else {
                1
            }
        }

        fn on_before_download(
            &self,
            browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            suggested_name: Option<&CefString>,
            callback: Option<&mut BeforeDownloadCallback>,
        ) -> i32 {
            let Some(policy) = current_surface_policy() else { return 1; };
            let (Some(item), Some(suggested_name), Some(callback)) =
                (download_item, suggested_name, callback) else { return 1; };
            let target = CefString::from(&item.url()).to_string();
            let suggested = suggested_name.to_string();
            let mime = CefString::from(&item.mime_type()).to_string();
            if is_chrome_extension_download(&target, &suggested, &mime, &policy) {
                // Delegate .crx / Chrome Web Store packages natively to Chromium Chrome Runtime.
                return 0;
            }
            let decision = before_download_decision(&target, &suggested, &policy);
            let Some(path) = decision.path else {
                emit(Event::DownloadRejected { filename: suggested });
                // Do not call Continue for a rejected suggestion. Returning 1
                // absorbs it; returning 0 would invoke Chrome's default shelf.
                return decision.return_value;
            };
            let Some(parent) = path.parent() else {
                emit(Event::DownloadRejected { filename: suggested });
                return decision.return_value;
            };
            if std::fs::create_dir_all(parent).is_err() {
                emit(Event::DownloadRejected { filename: suggested });
                return decision.return_value;
            }
            let filename = path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let (page_id, page_url) = browser
                .and_then(|browser| {
                    let page_id = logical_page_id(browser.identifier());
                    browser.main_frame().map(|frame| {
                        (page_id, CefString::from(&frame.url()).to_string())
                    })
                })
                .unwrap_or_default();
            let started_at_us = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_micros().min(i64::MAX as u128) as i64)
                .unwrap_or(0);
            let download_id = item.id();
            callback.cont(Some(&CefString::from(path.to_string_lossy().as_ref())), 0);
            mark_managed_download(download_id);
            emit(Event::DownloadStarted {
                filename,
                page_id,
                page_url,
                started_at_us,
            });
            decision.return_value
        }

        fn on_download_updated(
            &self,
            _browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            _callback: Option<&mut DownloadItemCallback>,
        ) {
            let Some(item) = download_item else { return; };
            let download_id = item.id();
            if !is_managed_download(download_id) {
                return;
            }
            if item.is_complete() == 0 && item.is_interrupted() == 0 && item.is_canceled() == 0 {
                return;
            }
            if !take_managed_download(download_id) {
                return;
            }
            let filename = CefString::from(&item.full_path()).to_string();
            let filename = std::path::Path::new(&filename)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            if filename.is_empty() {
                return;
            }
            emit(Event::DownloadCompleted {
                filename,
                success: item.is_complete() != 0,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        before_download_decision, download_blocked_event, is_chrome_extension_download,
        is_managed_download, navigation_allowed, page_creation_allowed,
        sanitize_load_extension_dirs, surface_can_download, surface_download_path,
        take_managed_download, validate_surface_policy,
    };
    use crate::protocol::{Event, SurfacePolicy};

    fn local_download_policy() -> SurfacePolicy {
        SurfacePolicy {
            navigation_origins: Some(vec!["http://localhost:13002".to_owned()]),
            download_directory: std::env::temp_dir(),
            allowed_download_extensions: vec!["mp4".to_owned()],
            filename_prefix: "studio-render".to_owned(),
            allow_data_downloads: true,
            allow_blob_downloads: true,
            download_origins: Some(vec!["http://localhost:13002".to_owned()]),
        }
    }

    #[test]
    fn denied_download_emits_feedback_before_cef_cancels_it() {
        let event = download_blocked_event(
            "http://localhost:55555/export.mp4",
            &local_download_policy(),
        )
        .expect("off-project download must produce a rejection event");

        assert!(matches!(
            event,
            Event::DownloadRejected { ref filename } if filename == "export.mp4"
        ));
    }

    #[test]
    fn allowed_surface_download_does_not_produce_a_rejection_event() {
        assert!(
            download_blocked_event(
                "http://localhost:13002/export.mp4",
                &local_download_policy(),
            )
            .is_none()
        );
    }

    #[test]
    fn empty_surface_policy_allows_blank_but_rejects_network_and_file_navigation() {
        let policy = SurfacePolicy {
            navigation_origins: Some(Vec::new()),
            download_directory: std::env::temp_dir(),
            allowed_download_extensions: Vec::new(),
            filename_prefix: "canvas-render".to_owned(),
            allow_data_downloads: false,
            allow_blob_downloads: false,
            download_origins: Some(Vec::new()),
        };

        validate_surface_policy(&policy)
            .expect("an empty extension allow-list is a valid deny-all download policy");
        assert!(surface_download_path("capture.mp4", &policy).is_none());
        assert!(download_blocked_event("http://127.0.0.1:17384/capture.mp4", &policy).is_some());
        assert!(navigation_allowed("about:blank", Some(&policy)));
        assert!(!navigation_allowed("about:blank", None));
        assert!(page_creation_allowed("about:blank", None));
        assert!(!page_creation_allowed("file:///C:/", None));
        assert!(!navigation_allowed(
            "http://127.0.0.1:17384/?tcRenderer=1",
            Some(&policy)
        ));
        assert!(!navigation_allowed("https://example.com/", Some(&policy)));
        assert!(!navigation_allowed("file:///C:/secret.txt", Some(&policy)));
    }

    #[test]
    fn empty_download_allow_list_fails_closed_for_an_allowed_origin() {
        let policy = SurfacePolicy {
            navigation_origins: Some(Vec::new()),
            download_directory: std::env::temp_dir(),
            allowed_download_extensions: Vec::new(),
            filename_prefix: "canvas-render".to_owned(),
            allow_data_downloads: false,
            allow_blob_downloads: false,
            download_origins: Some(vec!["http://127.0.0.1:17384".to_owned()]),
        };
        validate_surface_policy(&policy).expect("an empty allow-list means deny all downloads");

        let url = "http://127.0.0.1:17384/capture.mp4";
        assert!(!surface_can_download(url, &policy));
        assert!(download_blocked_event(url, &policy).is_some());
        let decision = before_download_decision(url, "capture.mp4", &policy);
        assert_eq!(
            decision.return_value, 1,
            "rejection is consumed instead of using Chrome default handling"
        );
        assert!(decision.path.is_none());
        assert!(surface_download_path("capture.mp4", &policy).is_none());
    }

    #[test]
    fn unrestricted_manual_browser_policy_keeps_safe_chrome_pages_and_http_navigation() {
        let policy = SurfacePolicy {
            navigation_origins: None,
            download_directory: std::env::temp_dir(),
            allowed_download_extensions: vec!["png".to_owned()],
            filename_prefix: "flow".to_owned(),
            allow_data_downloads: true,
            allow_blob_downloads: true,
            download_origins: None,
        };
        assert!(navigation_allowed(
            "https://flow.google.com/",
            Some(&policy)
        ));
        assert!(navigation_allowed(
            "http://example.test/path",
            Some(&policy)
        ));
        assert!(navigation_allowed("chrome://bookmarks/", Some(&policy)));
        assert!(navigation_allowed("chrome://extensions/", Some(&policy)));
        assert!(!navigation_allowed("file:///C:/secret.txt", Some(&policy)));
        assert!(!navigation_allowed(
            "https://user:pass@example.test/",
            Some(&policy)
        ));
    }

    #[test]
    fn extension_download_is_delegated_on_navigator_surface() {
        let policy = SurfacePolicy {
            navigation_origins: None,
            download_directory: std::env::temp_dir(),
            allowed_download_extensions: vec!["png".to_owned(), "mp4".to_owned()],
            filename_prefix: "flow".to_owned(),
            allow_data_downloads: true,
            allow_blob_downloads: true,
            download_origins: None,
        };
        assert!(is_chrome_extension_download(
            "https://clients2.googleusercontent.com/crx/blobs/abc123",
            "download",
            "application/octet-stream",
            &policy
        ));
        assert!(is_chrome_extension_download(
            "https://clients2.google.com/service/update2/crx?response=redirect",
            "",
            "",
            &policy
        ));
        assert!(is_chrome_extension_download(
            "https://chromewebstore.google.com/detail/foo/bar.crx",
            "",
            "",
            &policy
        ));
        assert!(is_chrome_extension_download(
            "https://example.org/ext",
            "ublock-lite.CRX",
            "",
            &policy
        ));
        assert!(is_chrome_extension_download(
            "https://example.org/ext",
            "bundle.bin",
            "application/x-chrome-extension",
            &policy
        ));
        assert!(!is_chrome_extension_download(
            "https://evil.example/clients2.googleusercontent.com/crx/fake",
            "image.png",
            "image/png",
            &policy
        ));
        assert!(!is_chrome_extension_download(
            "https://user:pass@clients2.googleusercontent.com/crx/abc",
            "",
            "",
            &policy
        ));
    }

    #[test]
    fn extension_download_stays_blocked_on_restricted_local_surface() {
        let policy = SurfacePolicy {
            navigation_origins: Some(vec!["http://127.0.0.1:3100".to_owned()]),
            download_directory: std::env::temp_dir(),
            allowed_download_extensions: vec!["png".to_owned()],
            filename_prefix: "tools".to_owned(),
            allow_data_downloads: false,
            allow_blob_downloads: false,
            download_origins: Some(vec!["http://127.0.0.1:3100".to_owned()]),
        };
        assert!(!is_chrome_extension_download(
            "https://clients2.googleusercontent.com/crx/blobs/abc123",
            "ext.crx",
            "application/x-chrome-extension",
            &policy
        ));
    }

    #[test]
    fn non_extension_rejected_download_is_never_marked_managed() {
        let policy = SurfacePolicy {
            navigation_origins: None,
            download_directory: std::env::temp_dir(),
            allowed_download_extensions: vec!["png".to_owned()],
            filename_prefix: "flow".to_owned(),
            allow_data_downloads: true,
            allow_blob_downloads: true,
            download_origins: None,
        };
        let decision = before_download_decision("https://example.org/app.exe", "app.exe", &policy);
        assert!(decision.path.is_none());
        assert_eq!(decision.return_value, 1);
        assert!(!is_managed_download(999_999));
        assert!(!take_managed_download(999_999));
    }

    #[test]
    fn sanitize_load_extension_dirs_filters_deduplicates_and_strips_verbatim_prefix() {
        let base = std::env::temp_dir().join(format!("tc-ext-dirs-{}", uuid::Uuid::new_v4()));
        let valid_a = base.join("ext-a");
        let valid_b = base.join("ext-b");
        let with_comma = base.join("ext,bad");
        let no_manifest = base.join("no-manifest");
        for d in [&valid_a, &valid_b, &with_comma, &no_manifest] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(valid_a.join("manifest.json"), "{}").unwrap();
        std::fs::write(valid_b.join("manifest.json"), "{}").unwrap();
        std::fs::write(with_comma.join("manifest.json"), "{}").unwrap();

        let result = sanitize_load_extension_dirs(&[
            valid_a.clone(),
            valid_a.clone(),
            with_comma,
            no_manifest,
            valid_b.clone(),
        ])
        .expect("at least two valid extension dirs");
        let parts: Vec<&str> = result.split(',').collect();
        assert_eq!(parts.len(), 2);
        assert!(!result.starts_with(r"\\?\"));
        assert!(!result.contains("ext,bad"));
        let _ = std::fs::remove_dir_all(&base);
    }
}
