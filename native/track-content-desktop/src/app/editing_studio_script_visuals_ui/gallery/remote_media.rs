//! Bounded, provider-scoped remote previews and full-media acquisition for the
//! Script Visuals gallery. All network and image decoding runs on gallery
//! workers; only small, validated RGBA thumbnails reach egui.

use std::{
    fs::{self, OpenOptions},
    io::{Cursor, Read, Write},
    net::{IpAddr, ToSocketAddrs},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use url::Url;

use crate::{
    editing_studio::{ScriptVisualCandidate, StudioStore, VisualCandidateKind},
    project_media_paths::{ProjectMediaCategory, ProjectMediaPaths},
};

const MAX_PAGE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_PREVIEW_BYTES: u64 = 8 * 1024 * 1024;
const MAX_IMAGE_PIXELS: u64 = 24_000_000;
const MAX_IMAGE_DIMENSION: u32 = 10_000;
const MAX_IMAGE_DECODE_BYTES: u64 = 128 * 1024 * 1024;
const MAX_THUMBNAIL_CACHE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_THUMBNAIL_CACHE_ENTRIES: usize = 48;
const MAX_REMOTE_IMAGE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_REMOTE_VIDEO_BYTES: u64 = 512 * 1024 * 1024;
const MAX_REMOTE_VIDEO_PIXELS: u64 = 40_000_000;
const MAX_REMOTE_VIDEO_DIMENSION: u32 = 8_192;
const MAX_REDIRECTS: usize = 5;
const MAX_SMALL_REQUEST_TIME: Duration = Duration::from_secs(30);
// reqwest 0.12.24 exposes read_timeout on the async builder, not the blocking
// builder used here. Keep the blocking budget below the former 180-second wait.
const MAX_LARGE_REQUEST_TIME: Duration = Duration::from_secs(90);
const THUMBNAIL_WIDTH: u32 = 640;
const THUMBNAIL_HEIGHT: u32 = 360;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct RemoteThumbnailKey {
    pub(super) candidate_id: String,
    pub(super) source_url: String,
}

impl RemoteThumbnailKey {
    pub(super) fn for_candidate(candidate: &ScriptVisualCandidate) -> Self {
        Self {
            candidate_id: candidate.candidate_id.clone(),
            source_url: candidate.source_url.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct RemoteSourceInfo {
    pub(super) provider_label: String,
    pub(super) full_media_url: Option<String>,
    pub(super) full_media_mime: Option<String>,
    pub(super) preview_cached: bool,
}

pub(super) struct ThumbnailPixels {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) rgba: Vec<u8>,
}

pub(super) struct PreviewResult {
    pub(super) info: RemoteSourceInfo,
    pub(super) preview: Result<ThumbnailPixels, String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Provider {
    Wikimedia,
    Pexels,
    Pixabay,
}

impl Provider {
    fn id(self) -> &'static str {
        match self {
            Self::Wikimedia => "wikimedia",
            Self::Pexels => "pexels",
            Self::Pixabay => "pixabay",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Wikimedia => "Wikimedia Commons",
            Self::Pexels => "Pexels",
            Self::Pixabay => "Pixabay",
        }
    }

    fn page_host(self, host: &str) -> bool {
        match self {
            Self::Wikimedia => host == "commons.wikimedia.org",
            Self::Pexels => matches!(host, "pexels.com" | "www.pexels.com"),
            Self::Pixabay => matches!(host, "pixabay.com" | "www.pixabay.com"),
        }
    }

    fn asset_host(self, host: &str) -> bool {
        match self {
            Self::Wikimedia => matches!(host, "upload.wikimedia.org" | "thumb.wikimedia.org"),
            Self::Pexels => matches!(host, "images.pexels.com" | "videos.pexels.com"),
            Self::Pixabay => host == "cdn.pixabay.com",
        }
    }
}

#[derive(Clone, Debug)]
struct ResolvedSource {
    preview_url: Option<String>,
    full_media_url: Option<String>,
    full_media_mime: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ThumbnailMetadata {
    version: u8,
    provider_id: String,
    source_url: String,
    preview_url: String,
    full_media_url: Option<String>,
    full_media_mime: Option<String>,
    original_sha256: String,
    thumbnail_sha256: String,
    width: u32,
    height: u32,
}

#[derive(Clone, Copy)]
enum RequestKind {
    Page,
    Asset,
}

pub(super) fn can_inspect_reference(raw: &str) -> bool {
    provider_for_url(raw).is_some()
}

pub(super) fn provider_label(raw: &str) -> Option<&'static str> {
    provider_for_url(raw).map(Provider::label)
}

pub(super) fn can_download_media(source_url: &str, info: &RemoteSourceInfo) -> bool {
    let Some(provider) = provider_for_url(source_url) else {
        return false;
    };
    if info.provider_label != provider.label() {
        return false;
    }
    let Some(raw_media_url) = info.full_media_url.as_deref() else {
        return false;
    };
    let Ok(media_url) = validate_url(provider, raw_media_url, RequestKind::Asset) else {
        return false;
    };
    media_type_metadata_is_valid(media_url, info.full_media_mime.as_deref())
}

pub(super) fn load_preview(raw: &str) -> Result<PreviewResult, String> {
    let provider = provider_for_url(raw)
        .ok_or_else(|| "L’aperçu réseau est réservé aux pages Wikimedia, Pexels et Pixabay sécurisées en HTTPS.".to_owned())?;

    if let Some(cached) = read_thumbnail_cache(provider, raw)? {
        return Ok(PreviewResult {
            info: RemoteSourceInfo {
                provider_label: provider.label().to_owned(),
                full_media_url: cached.0.full_media_url.clone(),
                full_media_mime: cached.0.full_media_mime.clone(),
                preview_cached: true,
            },
            preview: Ok(cached.1),
        });
    }

    let resolved = resolve_source(provider, raw)?;
    let mut info = RemoteSourceInfo {
        provider_label: provider.label().to_owned(),
        full_media_url: resolved.full_media_url.clone(),
        full_media_mime: resolved.full_media_mime.clone(),
        preview_cached: false,
    };
    let Some(preview_url) = resolved.preview_url.as_deref() else {
        return Ok(PreviewResult {
            info,
            preview: Err("La source fournit un média distant, mais aucune vignette publique n’est disponible.".into()),
        });
    };
    let mut cache_written = false;
    let preview = fetch_image_thumbnail(provider, preview_url).and_then(
        |(pixels, original_sha256, encoded)| {
            let metadata = ThumbnailMetadata {
                version: 1,
                provider_id: provider.id().into(),
                source_url: raw.to_owned(),
                preview_url: preview_url.to_owned(),
                full_media_url: resolved.full_media_url.clone(),
                full_media_mime: resolved.full_media_mime.clone(),
                original_sha256,
                thumbnail_sha256: format!("{:x}", Sha256::digest(&encoded)),
                width: pixels.width as u32,
                height: pixels.height as u32,
            };
            cache_written = write_thumbnail_cache(provider, raw, &metadata, &encoded).is_ok();
            Ok(pixels)
        },
    );
    info.preview_cached = cache_written;
    Ok(PreviewResult { info, preview })
}

#[derive(Clone)]
pub(super) struct DownloadedMedia {
    pub(super) category: ProjectMediaCategory,
    pub(super) kind: VisualCandidateKind,
    pub(super) path: String,
    pub(super) sha256: String,
    pub(super) duration_us: i64,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) fps_num: u32,
    pub(super) fps_den: u32,
    pub(super) provider_label: String,
    created_by_download: bool,
}

pub(super) fn download_full_media(
    project_id: &str,
    candidate: &ScriptVisualCandidate,
    info: &RemoteSourceInfo,
    cancelled: &AtomicBool,
) -> Result<DownloadedMedia, String> {
    if cancelled.load(Ordering::Acquire) {
        return Err("Le téléchargement a été annulé parce que le projet actif a changé.".into());
    }
    let source_url = info.full_media_url.as_deref().ok_or_else(|| {
        "Cette page ne fournit qu’un aperçu. Le média complet n’est pas téléchargeable de façon vérifiée.".to_owned()
    })?;
    let provider = provider_for_url(&candidate.source_url).ok_or_else(|| {
        "Fournisseur source non pris en charge pour l’acquisition média.".to_owned()
    })?;
    let url = validate_url(provider, source_url, RequestKind::Asset)?;
    let (mime, extension, category, max_bytes) = match info.full_media_mime.as_deref() {
        Some(mime) => supported_media_mime(Some(mime))?,
        None => infer_media_type_from_path(&url)?,
    };
    let request_deadline = Instant::now() + request_time_budget(max_bytes);
    let response = send_bounded_request_until(
        provider,
        url,
        RequestKind::Asset,
        max_bytes,
        Some(cancelled),
        request_deadline,
    )?;
    let response_mime = response_content_type(&response)?;
    if response_mime != mime {
        return Err(format!(
            "Le type MIME reçu ({response_mime}) ne correspond pas au média déclaré ({mime})."
        ));
    }
    let declared_length = response.content_length();
    if declared_length.is_some_and(|length| length == 0 || length > max_bytes) {
        return Err(format!(
            "Le média dépasse la limite de téléchargement de {} Mio ou est vide.",
            max_bytes / (1024 * 1024)
        ));
    }

    let paths = ProjectMediaPaths::for_project_id(project_id)?;
    let operation_id = uuid::Uuid::new_v4().to_string();
    let staging_dir = paths.ensure_staging_directory(category, &operation_id)?;
    let staged_name = format!(
        "remote-{}.{}",
        safe_token(&candidate.candidate_id),
        extension
    );
    let staged_path = staging_dir.join(staged_name);
    let mut created_final: Option<(PathBuf, String)> = None;
    let result = (|| {
        let (byte_count, sha256) = stream_to_new_file(
            response,
            &staged_path,
            max_bytes,
            cancelled,
            request_deadline,
        )?;
        if declared_length.is_some_and(|declared| declared != byte_count) {
            return Err(
                "Le média reçu est incomplet par rapport à sa taille HTTP déclarée.".to_owned(),
            );
        }
        let expected_size = if category == ProjectMediaCategory::Images {
            MAX_REMOTE_IMAGE_BYTES
        } else {
            MAX_REMOTE_VIDEO_BYTES
        };
        if byte_count == 0 || byte_count > expected_size {
            return Err(format!(
                "Le média dépasse la limite de {} Mio.",
                expected_size / (1024 * 1024)
            ));
        }

        if category == ProjectMediaCategory::Images {
            check_request_cancelled(Some(cancelled))?;
            let image_bytes = fs::read(&staged_path)
                .map_err(|error| format!("Fichier image reçu inaccessible : {error}"))?;
            validate_image_bytes(&image_bytes, mime)?;
            check_request_cancelled(Some(cancelled))?;
        }
        let inspected = super::super::local_sources::build_local_candidate_cancellable(
            &staged_path,
            candidate.passage_ids.clone(),
            cancelled,
        )?;
        if inspected.kind != VisualCandidateKind::Image
            && (inspected.media_width == 0
                || inspected.media_height == 0
                || inspected.media_duration_us <= 0)
        {
            return Err("Le conteneur vidéo n’expose ni dimensions ni durée valides.".into());
        }
        if inspected.kind == VisualCandidateKind::Video
            && (inspected.media_width > MAX_REMOTE_VIDEO_DIMENSION
                || inspected.media_height > MAX_REMOTE_VIDEO_DIMENSION
                || u64::from(inspected.media_width)
                    .saturating_mul(u64::from(inspected.media_height))
                    > MAX_REMOTE_VIDEO_PIXELS)
        {
            return Err(
                "La vidéo dépasse la limite de dimensions de 8 192 px ou 40 millions de pixels."
                    .into(),
            );
        }
        if inspected.media_sha256 != sha256 {
            return Err("L’empreinte du média a changé pendant sa validation.".to_owned());
        }

        let category_dir = paths.ensure_category_directory(category)?;
        let final_name = format!(
            "script-visual-{}-{}.{}",
            safe_token(&candidate.candidate_id),
            &sha256[..12],
            extension
        );
        let final_path = category_dir.join(&final_name);
        if final_path.exists() {
            let metadata = fs::symlink_metadata(&final_path).map_err(|error| error.to_string())?;
            if metadata.file_type().is_symlink() || !metadata.is_file() {
                return Err(
                    "Le chemin cible du hub est occupé par un fichier non régulier.".into(),
                );
            }
            if crate::editing_studio::hash_file(&final_path)? != sha256 {
                return Err("Le nom de média existe déjà avec un contenu différent.".into());
            }
            fs::remove_file(&staged_path).map_err(|error| error.to_string())?;
        } else {
            fs::rename(&staged_path, &final_path).map_err(|error| {
                format!("Impossible de ranger le média validé dans le hub : {error}")
            })?;
            created_final = Some((final_path.clone(), sha256.clone()));
        }
        if cancelled.load(Ordering::Acquire) {
            return Err(
                "Le téléchargement a été annulé parce que le projet actif a changé.".into(),
            );
        }
        let final_path = paths.resolve_existing_file(category, &final_name)?;
        if cancelled.load(Ordering::Acquire) {
            return Err(
                "Le téléchargement a été annulé parce que le projet actif a changé.".into(),
            );
        }
        Ok(DownloadedMedia {
            category,
            kind: inspected.kind,
            path: final_path.to_string_lossy().into_owned(),
            sha256,
            duration_us: inspected.media_duration_us,
            width: inspected.media_width,
            height: inspected.media_height,
            fps_num: inspected.media_fps_num,
            fps_den: inspected.media_fps_den,
            provider_label: info.provider_label.clone(),
            created_by_download: created_final.is_some(),
        })
    })();
    if result.is_err() {
        let _ = fs::remove_file(&staged_path);
        if let Some((final_path, expected_sha256)) = created_final
            && fs::symlink_metadata(&final_path)
                .is_ok_and(|metadata| metadata.is_file() && !metadata.file_type().is_symlink())
            && crate::editing_studio::hash_file(&final_path)
                .is_ok_and(|sha256| sha256 == expected_sha256)
        {
            let _ = fs::remove_file(final_path);
        }
    }
    result
}

pub(super) fn remove_unreferenced_media(project_id: &str, media: &DownloadedMedia) {
    if !media.created_by_download {
        return;
    }
    let Ok(paths) = ProjectMediaPaths::for_project_id(project_id) else {
        return;
    };
    let Some(file_name) = Path::new(&media.path)
        .file_name()
        .and_then(|name| name.to_str())
    else {
        return;
    };
    let Ok(existing) = paths.resolve_existing_file(media.category, file_name) else {
        return;
    };
    if existing.to_string_lossy() == media.path
        && crate::editing_studio::hash_file(&existing).is_ok_and(|sha256| sha256 == media.sha256)
        && !project_references_media(project_id, &existing)
    {
        let _ = fs::remove_file(existing);
    }
}

fn project_references_media(project_id: &str, media_path: &Path) -> bool {
    let Ok(store) = StudioStore::open() else {
        return true;
    };
    let Ok(compositions) = store.list_compositions(project_id) else {
        return true;
    };
    if compositions.iter().any(|composition| {
        composition
            .assets
            .iter()
            .any(|asset| media_path_matches(&asset.path, media_path))
    }) {
        return true;
    }
    match store.list_script_visual_documents(project_id) {
        Ok(documents) => documents.iter().any(|document| {
            document
                .candidates
                .iter()
                .any(|candidate| media_path_matches(&candidate.media_path, media_path))
        }),
        Err(_) => true,
    }
}

fn media_path_matches(stored_path: &str, media_path: &Path) -> bool {
    if stored_path.is_empty() {
        return false;
    }
    let stored_path = Path::new(stored_path);
    stored_path == media_path
        || stored_path
            .canonicalize()
            .is_ok_and(|canonical| canonical == media_path)
}

fn resolve_source(provider: Provider, raw: &str) -> Result<ResolvedSource, String> {
    let source_url = validate_url(provider, raw, RequestKind::Page)
        .or_else(|_| validate_url(provider, raw, RequestKind::Asset))?;
    let host = source_url.host_str().unwrap_or_default();
    if provider.page_host(host) {
        return match provider {
            Provider::Wikimedia => resolve_wikimedia_file_page(provider, &source_url),
            Provider::Pexels | Provider::Pixabay => resolve_open_graph_page(provider, &source_url),
        };
    }
    let path = source_url.path().to_ascii_lowercase();
    let is_image = [".jpg", ".jpeg", ".png", ".webp"]
        .iter()
        .any(|ext| path.ends_with(ext));
    let is_video = path.ends_with(".mp4");
    let full_media_url = match provider {
        Provider::Wikimedia => {
            (is_image && host != "thumb.wikimedia.org" && !path.contains("/thumb/"))
                .then(|| source_url.to_string())
        }
        Provider::Pexels | Provider::Pixabay => is_video.then(|| source_url.to_string()),
    };
    Ok(ResolvedSource {
        preview_url: is_image.then(|| source_url.to_string()),
        full_media_url,
        full_media_mime: None,
    })
}

fn resolve_wikimedia_file_page(
    provider: Provider,
    page_url: &Url,
) -> Result<ResolvedSource, String> {
    let Some(title) = wikimedia_file_title(page_url) else {
        return Err("Le lien Wikimedia doit cibler une page File: pour identifier l’aperçu et le fichier source.".into());
    };
    let mut api_url = Url::parse("https://commons.wikimedia.org/w/api.php").unwrap();
    api_url
        .query_pairs_mut()
        .append_pair("action", "query")
        .append_pair("format", "json")
        .append_pair("formatversion", "2")
        .append_pair("prop", "imageinfo")
        .append_pair("iiprop", "url|mime|size|sha1")
        .append_pair("iiurlwidth", "640")
        .append_pair("titles", &title);
    let response =
        send_bounded_request(provider, api_url, RequestKind::Page, MAX_PAGE_BYTES, None)?;
    let mime = response_content_type(&response)?;
    if mime != "application/json" && mime != "text/json" {
        return Err("L’API Wikimedia n’a pas renvoyé de JSON.".into());
    }
    let bytes = read_response_bounded(response, MAX_PAGE_BYTES)?;
    let value: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Réponse API Wikimedia illisible : {error}"))?;
    let image_info = value
        .get("query")
        .and_then(|query| query.get("pages"))
        .and_then(serde_json::Value::as_array)
        .and_then(|pages| pages.first())
        .and_then(|page| page.get("imageinfo"))
        .and_then(serde_json::Value::as_array)
        .and_then(|entries| entries.first())
        .ok_or_else(|| {
            "La page Wikimedia ne référence pas de fichier image exploitable.".to_owned()
        })?;
    let full_url = image_info
        .get("url")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "L’API Wikimedia n’a pas fourni l’URL du fichier complet.".to_owned())?;
    let preview_url = image_info
        .get("thumburl")
        .and_then(serde_json::Value::as_str)
        .unwrap_or(full_url);
    let mime = image_info
        .get("mime")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    let size = image_info.get("size").and_then(serde_json::Value::as_u64);
    if size.is_some_and(|size| size == 0 || size > MAX_REMOTE_IMAGE_BYTES) {
        return Err("Le fichier Wikimedia dépasse la limite de 32 Mio.".into());
    }
    validate_url(provider, full_url, RequestKind::Asset)?;
    validate_url(provider, preview_url, RequestKind::Asset)?;
    Ok(ResolvedSource {
        preview_url: Some(preview_url.to_owned()),
        full_media_url: Some(full_url.to_owned()),
        full_media_mime: mime,
    })
}

fn resolve_open_graph_page(provider: Provider, page_url: &Url) -> Result<ResolvedSource, String> {
    let response = send_bounded_request(
        provider,
        page_url.clone(),
        RequestKind::Page,
        MAX_PAGE_BYTES,
        None,
    )?;
    let mime = response_content_type(&response)?;
    if mime != "text/html" && mime != "application/xhtml+xml" {
        return Err("La page fournisseur ne renvoie pas de HTML.".into());
    }
    let html =
        String::from_utf8_lossy(&read_response_bounded(response, MAX_PAGE_BYTES)?).into_owned();
    let image = html_meta_content(&html, &["og:image", "og:image:secure_url"])
        .and_then(|value| page_url.join(&decode_html_attribute(&value)).ok())
        .filter(|url| validate_url(provider, url.as_str(), RequestKind::Asset).is_ok());
    let video = html_meta_content(&html, &["og:video:secure_url", "og:video"])
        .and_then(|value| page_url.join(&decode_html_attribute(&value)).ok())
        .filter(|url| {
            url.path().to_ascii_lowercase().ends_with(".mp4")
                && validate_url(provider, url.as_str(), RequestKind::Asset).is_ok()
        });
    let (full_media_url, full_media_mime) = if let Some(video_url) = video.as_ref() {
        (Some(video_url.to_string()), Some("video/mp4".to_owned()))
    } else if let Some(image_url) = image.as_ref() {
        let inferred_mime = match infer_media_type_from_path(image_url) {
            Ok((mime, _, _, _)) => mime.to_owned(),
            Err(_) => "image/jpeg".to_owned(),
        };
        (Some(image_url.to_string()), Some(inferred_mime))
    } else {
        (None, None)
    };
    Ok(ResolvedSource {
        preview_url: image.map(|url| url.to_string()),
        full_media_url,
        full_media_mime,
    })
}

fn html_meta_content(html: &str, property_names: &[&str]) -> Option<String> {
    let bytes = html.as_bytes();
    let lower = html.to_ascii_lowercase();
    let mut cursor = 0;
    while cursor < bytes.len() {
        let relative = lower[cursor..].find("<meta")?;
        let start = cursor + relative;
        let tag_end = html[start..].find('>')? + start;
        let tag = &html[start..=tag_end];
        let property = html_attribute(tag, "property").or_else(|| html_attribute(tag, "name"));
        if property_names.iter().any(|name| {
            property
                .as_deref()
                .is_some_and(|value| value.eq_ignore_ascii_case(name))
        }) {
            if let Some(content) = html_attribute(tag, "content")
                && !content.trim().is_empty()
            {
                return Some(content);
            }
        }
        cursor = tag_end.saturating_add(1);
    }
    None
}

fn html_attribute(tag: &str, target: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let mut index = 1;
    while index < bytes.len() {
        while index < bytes.len() && (bytes[index].is_ascii_whitespace() || bytes[index] == b'/') {
            index += 1;
        }
        let key_start = index;
        while index < bytes.len()
            && !bytes[index].is_ascii_whitespace()
            && !matches!(bytes[index], b'=' | b'>' | b'/')
        {
            index += 1;
        }
        if key_start == index {
            index += 1;
            continue;
        }
        let key = &tag[key_start..index];
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() || bytes[index] != b'=' {
            continue;
        }
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() {
            break;
        }
        let (value_start, value_end) = match bytes[index] {
            b'\'' | b'"' => {
                let quote = bytes[index];
                index += 1;
                let value_start = index;
                while index < bytes.len() && bytes[index] != quote {
                    index += 1;
                }
                let value_end = index;
                index = index.saturating_add(1);
                (value_start, value_end)
            }
            _ => {
                let value_start = index;
                while index < bytes.len()
                    && !bytes[index].is_ascii_whitespace()
                    && bytes[index] != b'>'
                {
                    index += 1;
                }
                (value_start, index)
            }
        };
        if key.eq_ignore_ascii_case(target) {
            return Some(tag[value_start..value_end].to_owned());
        }
    }
    None
}

fn decode_html_attribute(value: &str) -> String {
    value
        .replace("&amp;", "&")
        .replace("&#38;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

fn wikimedia_file_title(page_url: &Url) -> Option<String> {
    let path = percent_decode_path(page_url.path());
    let title = path.strip_prefix("/wiki/")?;
    title
        .get(..5)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("File:"))
        .then(|| title.replace('_', " "))
}

fn percent_decode_path(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let (Some(high), Some(low)) = (hex(bytes[index + 1]), hex(bytes[index + 2]))
        {
            decoded.push(high * 16 + low);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn hex(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}

fn provider_for_url(raw: &str) -> Option<Provider> {
    let url = Url::parse(raw).ok()?;
    if url.scheme() != "https"
        || url.port().is_some_and(|port| port != 443)
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    [Provider::Wikimedia, Provider::Pexels, Provider::Pixabay]
        .into_iter()
        .find(|provider| provider.page_host(&host) || provider.asset_host(&host))
}

fn validate_url(provider: Provider, raw: &str, kind: RequestKind) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|_| "URL fournisseur invalide.".to_owned())?;
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    let allowed_host = match kind {
        RequestKind::Page => provider.page_host(&host),
        RequestKind::Asset => provider.asset_host(&host),
    };
    if url.scheme() != "https"
        || url.port().is_some_and(|port| port != 443)
        || !url.username().is_empty()
        || url.password().is_some()
        || !allowed_host
    {
        return Err(
            "Destination refusée : HTTPS, port 443 et hôte fournisseur exact requis.".into(),
        );
    }
    Ok(url)
}

fn check_request_cancelled(cancelled: Option<&AtomicBool>) -> Result<(), String> {
    if cancelled.is_some_and(|flag| flag.load(Ordering::Acquire)) {
        Err("Le téléchargement a été annulé parce que le projet actif a changé.".into())
    } else {
        Ok(())
    }
}

fn request_time_budget(max_bytes: u64) -> Duration {
    if max_bytes > MAX_PREVIEW_BYTES {
        MAX_LARGE_REQUEST_TIME
    } else {
        MAX_SMALL_REQUEST_TIME
    }
}

fn send_bounded_request(
    provider: Provider,
    start: Url,
    kind: RequestKind,
    max_bytes: u64,
    cancelled: Option<&AtomicBool>,
) -> Result<reqwest::blocking::Response, String> {
    send_bounded_request_until(
        provider,
        start,
        kind,
        max_bytes,
        cancelled,
        Instant::now() + request_time_budget(max_bytes),
    )
}

fn send_bounded_request_until(
    provider: Provider,
    start: Url,
    kind: RequestKind,
    max_bytes: u64,
    cancelled: Option<&AtomicBool>,
    deadline: Instant,
) -> Result<reqwest::blocking::Response, String> {
    let mut current = validate_url(provider, start.as_str(), kind)?;
    for redirect in 0..=MAX_REDIRECTS {
        check_request_cancelled(cancelled)?;
        let host = current.host_str().ok_or("URL sans hôte")?;
        let addresses = resolve_public_host_interruptible(host, cancelled, deadline)?;
        check_request_cancelled(cancelled)?;
        let timeout = deadline.saturating_duration_since(Instant::now());
        if timeout.is_zero() {
            return Err("Le délai maximal de la requête fournisseur est dépassé.".into());
        }
        let client = reqwest::blocking::Client::builder()
            .no_proxy()
            .resolve_to_addrs(host, &addresses)
            .connect_timeout(Duration::from_secs(8))
            .timeout(timeout)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("TrackContentDesktop/1.0 (https://github.com/track-content; contact@trackcontent.local)")
            .build()
            .map_err(|error| {
                format!(
                    "Impossible de préparer la requête fournisseur : {}",
                    error.without_url()
                )
            })?;
        check_request_cancelled(cancelled)?;
        let response =
            send_request_interruptible(client, current.clone(), timeout, cancelled, deadline)?;
        check_request_cancelled(cancelled)?;
        if response.status().is_redirection() {
            if redirect == MAX_REDIRECTS {
                return Err("Trop de redirections vers la source externe.".into());
            }
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|header| header.to_str().ok())
                .ok_or_else(|| "Redirection externe sans destination exploitable.".to_owned())?;
            let next = current
                .join(location)
                .map_err(|_| "Destination de redirection invalide.".to_owned())?;
            check_request_cancelled(cancelled)?;
            current = validate_url(provider, next.as_str(), kind)?;
            continue;
        }
        if !response.status().is_success() {
            return Err(format!(
                "Le téléchargement a répondu HTTP {}.",
                response.status().as_u16()
            ));
        }
        if response
            .content_length()
            .is_some_and(|length| length > max_bytes)
        {
            return Err(format!(
                "La réponse dépasse la limite de {} Mio.",
                max_bytes / (1024 * 1024)
            ));
        }
        return Ok(response);
    }
    Err("Redirections interrompues.".into())
}

fn resolve_public_host_interruptible(
    host: &str,
    cancelled: Option<&AtomicBool>,
    deadline: Instant,
) -> Result<Vec<std::net::SocketAddr>, String> {
    let host = host.to_owned();
    let (sender, receiver) = mpsc::sync_channel(1);
    thread::Builder::new()
        .name("script-visual-dns".into())
        .spawn(move || {
            let result = resolve_public_host(&host);
            let _ = sender.send(result);
        })
        .map_err(|error| format!("Impossible de démarrer la résolution DNS : {error}"))?;
    wait_for_dns_resolution(receiver, cancelled, deadline)
}

fn wait_for_dns_resolution(
    receiver: mpsc::Receiver<Result<Vec<std::net::SocketAddr>, String>>,
    cancelled: Option<&AtomicBool>,
    deadline: Instant,
) -> Result<Vec<std::net::SocketAddr>, String> {
    wait_for_worker_result(&receiver, cancelled, deadline, "résolution DNS")
}

fn send_request_interruptible(
    client: reqwest::blocking::Client,
    url: Url,
    timeout: Duration,
    cancelled: Option<&AtomicBool>,
    deadline: Instant,
) -> Result<reqwest::blocking::Response, String> {
    let request = client.get(url).timeout(timeout);
    let Some(cancelled) = cancelled else {
        return request
            .send()
            .map_err(|error| format!("Requête fournisseur échouée : {}", error.without_url()));
    };

    let (sender, receiver) = mpsc::sync_channel(1);
    thread::Builder::new()
        .name("script-visual-http-request".into())
        .spawn(move || {
            let result = request
                .send()
                .map_err(|error| format!("Requête fournisseur échouée : {}", error.without_url()));
            let _ = sender.send(result);
        })
        .map_err(|error| format!("Impossible de démarrer la requête fournisseur : {error}"))?;
    wait_for_worker_result(&receiver, Some(cancelled), deadline, "requête fournisseur")
}

fn wait_for_worker_result<T>(
    receiver: &mpsc::Receiver<Result<T, String>>,
    cancelled: Option<&AtomicBool>,
    deadline: Instant,
    operation: &str,
) -> Result<T, String> {
    loop {
        check_request_cancelled(cancelled)?;
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(format!("Le délai maximal de {operation} est dépassé."));
        }
        match receiver.recv_timeout(remaining.min(Duration::from_millis(100))) {
            Ok(result) => return result,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(format!("Le travail de {operation} a été interrompu."));
            }
        }
    }
}

fn resolve_public_host(host: &str) -> Result<Vec<std::net::SocketAddr>, String> {
    let addresses = (host, 443)
        .to_socket_addrs()
        .map_err(|error| format!("Impossible de résoudre l’hôte fournisseur : {error}"))?
        .collect::<Vec<_>>();
    if addresses.is_empty() || addresses.iter().any(|address| !is_public_ip(address.ip())) {
        return Err(
            "L’hôte fournisseur ne résout pas exclusivement vers des adresses publiques.".into(),
        );
    }
    Ok(addresses)
}

fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let octets = ip.octets();
            !ip.is_private()
                && !ip.is_loopback()
                && !ip.is_link_local()
                && !ip.is_broadcast()
                && !ip.is_unspecified()
                && !ip.is_multicast()
                && octets[0] != 0
                && !(octets[0] == 100 && (64..=127).contains(&octets[1]))
                && !(octets[0] == 192 && octets[1] == 0 && octets[2] == 0)
                && !(octets[0] == 192 && octets[1] == 0 && octets[2] == 2)
                && !(octets[0] == 192 && octets[1] == 88 && octets[2] == 99)
                && !(octets[0] == 198 && (18..=19).contains(&octets[1]))
                && !(octets[0] == 198 && octets[1] == 51 && octets[2] == 100)
                && !(octets[0] == 203 && octets[1] == 0 && octets[2] == 113)
                && octets[0] < 224
        }
        IpAddr::V6(ip) => {
            if let Some(mapped) = ip.to_ipv4_mapped() {
                return is_public_ip(IpAddr::V4(mapped));
            }
            let octets = ip.octets();
            (octets[0] & 0xe0) == 0x20
                && !ip.is_loopback()
                && !ip.is_unspecified()
                && !ip.is_multicast()
                && !(octets[0] == 0x20
                    && octets[1] == 0x01
                    && octets[2] == 0x0d
                    && octets[3] == 0xb8)
                && !(octets[0] == 0x20
                    && octets[1] == 0x01
                    && octets[2] == 0x00
                    && octets[3] == 0x00)
                && !(octets[0] == 0x20 && octets[1] == 0x02)
                && !(octets[0] == 0x3f && octets[1] == 0xff)
        }
    }
}

fn response_content_type(response: &reqwest::blocking::Response) -> Result<String, String> {
    response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| {
            value
                .split(';')
                .next()
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase()
        })
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "La réponse ne déclare aucun type MIME.".to_owned())
}

fn read_response_bounded(
    response: reqwest::blocking::Response,
    max_bytes: u64,
) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    response
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Lecture de la réponse externe impossible : {error}"))?;
    if bytes.is_empty() || bytes.len() as u64 > max_bytes {
        return Err(format!(
            "La réponse externe dépasse {} Mio ou est vide.",
            max_bytes / (1024 * 1024)
        ));
    }
    Ok(bytes)
}

fn fetch_image_thumbnail(
    provider: Provider,
    raw_url: &str,
) -> Result<(ThumbnailPixels, String, Vec<u8>), String> {
    let url = validate_url(provider, raw_url, RequestKind::Asset)?;
    let response =
        send_bounded_request(provider, url, RequestKind::Asset, MAX_PREVIEW_BYTES, None)?;
    let mime = response_content_type(&response)?;
    let bytes = read_response_bounded(response, MAX_PREVIEW_BYTES)?;
    let expected_format = image_format_for_mime(&mime)
        .ok_or_else(|| format!("Type MIME d’aperçu refusé : {mime}."))?;
    let actual_format = image::guess_format(&bytes)
        .map_err(|error| format!("La vignette ne contient pas une image reconnue : {error}"))?;
    if actual_format != expected_format {
        return Err(
            "Le contenu réel de la vignette ne correspond pas au type MIME annoncé.".into(),
        );
    }
    let reader = image::ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|error| format!("En-tête de vignette illisible : {error}"))?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|error| format!("Dimensions de vignette illisibles : {error}"))?;
    if width == 0
        || height == 0
        || u64::from(width).saturating_mul(u64::from(height)) > MAX_IMAGE_PIXELS
    {
        return Err("La vignette dépasse 24 millions de pixels.".into());
    }
    let mut reader = image::ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|error| format!("Format d’image illisible : {error}"))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(10_000);
    limits.max_image_height = Some(10_000);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let decoded = reader
        .decode()
        .map_err(|error| format!("Décodage de vignette impossible : {error}"))?;
    let thumb = decoded
        .thumbnail(THUMBNAIL_WIDTH, THUMBNAIL_HEIGHT)
        .to_rgba8();
    let thumb_width = thumb.width();
    let thumb_height = thumb.height();
    let mut encoded = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(thumb.clone())
        .write_to(&mut encoded, image::ImageFormat::WebP)
        .map_err(|error| format!("Encodage de la vignette cache impossible : {error}"))?;
    let encoded = encoded.into_inner();
    if encoded.len() as u64 > MAX_PREVIEW_BYTES {
        return Err("La vignette réduite dépasse la limite de cache.".into());
    }
    let pixels = ThumbnailPixels {
        width: thumb_width as usize,
        height: thumb_height as usize,
        rgba: thumb.into_raw(),
    };
    let original_sha = format!("{:x}", Sha256::digest(&bytes));
    Ok((pixels, original_sha, encoded))
}

fn image_format_for_mime(mime: &str) -> Option<image::ImageFormat> {
    match mime {
        "image/jpeg" => Some(image::ImageFormat::Jpeg),
        "image/png" => Some(image::ImageFormat::Png),
        "image/webp" => Some(image::ImageFormat::WebP),
        _ => None,
    }
}

fn supported_media_mime(
    raw: Option<&str>,
) -> Result<(&'static str, &'static str, ProjectMediaCategory, u64), String> {
    match raw
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "image/jpeg" => Ok((
            "image/jpeg",
            "jpg",
            ProjectMediaCategory::Images,
            MAX_REMOTE_IMAGE_BYTES,
        )),
        "image/png" => Ok((
            "image/png",
            "png",
            ProjectMediaCategory::Images,
            MAX_REMOTE_IMAGE_BYTES,
        )),
        "image/webp" => Ok((
            "image/webp",
            "webp",
            ProjectMediaCategory::Images,
            MAX_REMOTE_IMAGE_BYTES,
        )),
        "video/mp4" => Ok((
            "video/mp4",
            "mp4",
            ProjectMediaCategory::Broll,
            MAX_REMOTE_VIDEO_BYTES,
        )),
        _ => Err("Type MIME média refusé : JPG, PNG, WebP et MP4 uniquement.".into()),
    }
}

fn infer_media_type_from_path(
    url: &Url,
) -> Result<(&'static str, &'static str, ProjectMediaCategory, u64), String> {
    let path = url.path().to_ascii_lowercase();
    match path.rsplit('.').next().unwrap_or_default() {
        "jpg" | "jpeg" => supported_media_mime(Some("image/jpeg")),
        "png" => supported_media_mime(Some("image/png")),
        "webp" => supported_media_mime(Some("image/webp")),
        "mp4" => supported_media_mime(Some("video/mp4")),
        _ => Err("L’URL média n’identifie pas un format pris en charge.".into()),
    }
}

fn media_type_metadata_is_valid(url: Url, mime: Option<&str>) -> bool {
    let inferred = infer_media_type_from_path(&url);
    match mime {
        Some(mime) => {
            let Ok((declared_mime, _, _, _)) = supported_media_mime(Some(mime)) else {
                return false;
            };
            match inferred {
                Ok((path_mime, _, _, _)) => path_mime == declared_mime,
                Err(_) => !has_known_media_extension(&url),
            }
        }
        None => inferred.is_ok(),
    }
}

fn has_known_media_extension(url: &Url) -> bool {
    matches!(
        url.path()
            .to_ascii_lowercase()
            .rsplit('.')
            .next()
            .unwrap_or_default(),
        "jpg" | "jpeg" | "png" | "webp" | "mp4"
    )
}

fn validate_image_dimensions(width: u32, height: u32) -> Result<(), String> {
    if width == 0
        || height == 0
        || width > MAX_IMAGE_DIMENSION
        || height > MAX_IMAGE_DIMENSION
        || u64::from(width).saturating_mul(u64::from(height)) > MAX_IMAGE_PIXELS
    {
        return Err("L’image dépasse les limites de dimensions ou 24 millions de pixels.".into());
    }
    Ok(())
}

fn validate_image_bytes(bytes: &[u8], mime: &str) -> Result<(u32, u32), String> {
    let expected = image_format_for_mime(mime).ok_or_else(|| "Type image refusé.".to_owned())?;
    let actual = image::guess_format(bytes)
        .map_err(|error| format!("Format du fichier image impossible à identifier : {error}"))?;
    if actual != expected {
        return Err("Le fichier image complet ne correspond pas au type MIME reçu.".into());
    }
    let reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| format!("Format du fichier image impossible à identifier : {error}"))?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|error| format!("Dimensions du fichier image illisibles : {error}"))?;
    validate_image_dimensions(width, height)?;

    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| format!("Format du fichier image impossible à identifier : {error}"))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    limits.max_alloc = Some(MAX_IMAGE_DECODE_BYTES);
    reader.limits(limits);
    let decoded = reader
        .decode()
        .map_err(|error| format!("Décodage complet du fichier image impossible : {error}"))?;
    if decoded.width() != width || decoded.height() != height {
        return Err("Le fichier image complet ne correspond pas au type MIME reçu.".into());
    }
    Ok((width, height))
}

fn stream_to_new_file(
    mut response: reqwest::blocking::Response,
    destination: &Path,
    max_bytes: u64,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<(u64, String), String> {
    check_request_cancelled(Some(cancelled))?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
        .map_err(|error| format!("Impossible de préparer le fichier de staging : {error}"))?;
    let mut digest = Sha256::new();
    let (sender, receiver) = mpsc::sync_channel(1);
    thread::Builder::new()
        .name("script-visual-http-body".into())
        .spawn(move || {
            let mut buffer = [0u8; 64 * 1024];
            loop {
                let message = match response.read(&mut buffer) {
                    Ok(0) => {
                        let _ = sender.send(Ok(None));
                        break;
                    }
                    Ok(read) => Ok(Some(buffer[..read].to_vec())),
                    Err(error) => Err(format!("Lecture du média externe interrompue : {error}")),
                };
                let is_error = message.is_err();
                if sender.send(message).is_err() || is_error {
                    break;
                }
            }
        })
        .map_err(|error| format!("Impossible de démarrer la lecture du média : {error}"))?;
    let mut count = 0u64;
    loop {
        let Some(chunk) = wait_for_worker_result(
            &receiver,
            Some(cancelled),
            deadline,
            "lecture du média externe",
        )?
        else {
            break;
        };
        count = count.saturating_add(chunk.len() as u64);
        if count > max_bytes {
            return Err(format!(
                "Le média dépasse la limite de {} Mio.",
                max_bytes / (1024 * 1024)
            ));
        }
        file.write_all(&chunk)
            .map_err(|error| format!("Écriture du staging média impossible : {error}"))?;
        digest.update(&chunk);
    }
    file.flush()
        .map_err(|error| format!("Fermeture du média staging impossible : {error}"))?;
    file.sync_all()
        .map_err(|error| format!("Synchronisation du média staging impossible : {error}"))?;
    Ok((count, format!("{:x}", digest.finalize())))
}

fn safe_token(value: &str) -> String {
    let safe = value
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
        .take(48)
        .collect::<String>();
    if safe.is_empty() {
        "candidate".into()
    } else {
        safe
    }
}

fn cache_key(provider: Provider, source_url: &str) -> String {
    format!(
        "{:x}",
        Sha256::digest(format!("{}\n{}", provider.id(), source_url).as_bytes())
    )
}

fn cache_directory(create: bool) -> Result<PathBuf, String> {
    let root = crate::desktop_data::root()?;
    let canonical_root = root
        .canonicalize()
        .map_err(|error| format!("Profil Desktop introuvable pour le cache d’aperçu : {error}"))?;
    let mut current = canonical_root.clone();
    for component in ["cache", "script-visuals-thumbnails"] {
        current.push(component);
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                return Err("Le cache Desktop traverse un lien symbolique ou un fichier.".into());
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && create => {
                fs::create_dir(&current)
                    .map_err(|error| format!("Création du cache Desktop impossible : {error}"))?;
                let metadata = fs::symlink_metadata(&current).map_err(|error| error.to_string())?;
                if metadata.file_type().is_symlink() || !metadata.is_dir() {
                    return Err("Le nouveau cache Desktop n’est pas un dossier régulier.".into());
                }
            }
            Err(error) => return Err(format!("Cache Desktop absent ou illisible : {error}")),
        }
        current = current
            .canonicalize()
            .map_err(|error| format!("Cache Desktop illisible : {error}"))?;
        if !current.starts_with(&canonical_root) {
            return Err("Le cache d’aperçu sort du profil Desktop.".into());
        }
    }
    Ok(current)
}

fn cache_paths(
    provider: Provider,
    source_url: &str,
    create: bool,
) -> Result<(PathBuf, PathBuf), String> {
    let directory = cache_directory(create)?;
    let key = cache_key(provider, source_url);
    Ok((
        directory.join(format!("thumb-{key}.webp")),
        directory.join(format!("thumb-{key}.json")),
    ))
}

fn read_thumbnail_cache(
    provider: Provider,
    source_url: &str,
) -> Result<Option<(ThumbnailMetadata, ThumbnailPixels)>, String> {
    let (image_path, metadata_path) = match cache_paths(provider, source_url, false) {
        Ok(paths) => paths,
        Err(error) if error.contains("absent") || error.contains("introuvable") => return Ok(None),
        Err(error) => return Err(error),
    };
    match fs::symlink_metadata(&metadata_path) {
        Ok(metadata)
            if metadata.is_file()
                && !metadata.file_type().is_symlink()
                && metadata.len() <= 16 * 1024 => {}
        Ok(_) => return Ok(None),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("Lecture du cache d’aperçu impossible : {error}")),
    }
    let image_metadata = match fs::symlink_metadata(&image_path) {
        Ok(metadata)
            if metadata.is_file()
                && !metadata.file_type().is_symlink()
                && metadata.len() <= MAX_PREVIEW_BYTES =>
        {
            metadata
        }
        Ok(_) => return Ok(None),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!(
                "Lecture de la vignette en cache impossible : {error}"
            ));
        }
    };
    let metadata_bytes = fs::read(&metadata_path).map_err(|error| error.to_string())?;
    let Ok(metadata) = serde_json::from_slice::<ThumbnailMetadata>(&metadata_bytes) else {
        remove_cache_entry(&image_path, &metadata_path);
        return Ok(None);
    };
    if metadata.version != 1
        || metadata.provider_id != provider.id()
        || metadata.source_url != source_url
    {
        remove_cache_entry(&image_path, &metadata_path);
        return Ok(None);
    }
    let cache_media_valid = match metadata.full_media_url.as_deref() {
        Some(raw_url) => validate_url(provider, raw_url, RequestKind::Asset).is_ok_and(|url| {
            media_type_metadata_is_valid(url, metadata.full_media_mime.as_deref())
        }),
        None => metadata.full_media_mime.is_none(),
    };
    if validate_url(provider, &metadata.preview_url, RequestKind::Asset).is_err()
        || !cache_media_valid
    {
        remove_cache_entry(&image_path, &metadata_path);
        return Ok(None);
    }
    let bytes = fs::read(&image_path).map_err(|error| error.to_string())?;
    if bytes.len() as u64 != image_metadata.len()
        || format!("{:x}", Sha256::digest(&bytes)) != metadata.thumbnail_sha256
    {
        remove_cache_entry(&image_path, &metadata_path);
        return Ok(None);
    }
    let pixels = match decode_cached_thumbnail(&bytes, metadata.width, metadata.height) {
        Ok(pixels) => pixels,
        Err(_) => {
            remove_cache_entry(&image_path, &metadata_path);
            return Ok(None);
        }
    };
    Ok(Some((metadata, pixels)))
}

fn remove_cache_entry(image_path: &Path, metadata_path: &Path) {
    for path in [image_path, metadata_path] {
        if fs::symlink_metadata(path)
            .is_ok_and(|metadata| metadata.is_file() && !metadata.file_type().is_symlink())
        {
            let _ = fs::remove_file(path);
        }
    }
}

fn decode_cached_thumbnail(
    bytes: &[u8],
    expected_width: u32,
    expected_height: u32,
) -> Result<ThumbnailPixels, String> {
    if image::guess_format(bytes).map_err(|error| error.to_string())? != image::ImageFormat::WebP {
        return Err("Format de vignette en cache non pris en charge.".into());
    }
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(THUMBNAIL_WIDTH);
    limits.max_image_height = Some(THUMBNAIL_HEIGHT);
    limits.max_alloc = Some(4 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().map_err(|error| error.to_string())?;
    if image.width() != expected_width || image.height() != expected_height {
        return Err("Dimensions du cache d’aperçu incohérentes.".into());
    }
    let rgba = image.to_rgba8();
    Ok(ThumbnailPixels {
        width: rgba.width() as usize,
        height: rgba.height() as usize,
        rgba: rgba.into_raw(),
    })
}

fn write_thumbnail_cache(
    provider: Provider,
    source_url: &str,
    metadata: &ThumbnailMetadata,
    encoded: &[u8],
) -> Result<(), String> {
    let (image_path, metadata_path) = cache_paths(provider, source_url, true)?;
    let directory = image_path.parent().ok_or("Dossier cache invalide")?;
    let image_temp = directory.join(format!("thumb-{}.tmp", uuid::Uuid::new_v4()));
    let metadata_temp = directory.join(format!("thumb-{}.json.tmp", uuid::Uuid::new_v4()));
    write_new_file(&image_temp, encoded)?;
    let metadata_bytes = serde_json::to_vec(metadata)
        .map_err(|error| format!("Sérialisation du cache d’aperçu impossible : {error}"))?;
    if let Err(error) = write_new_file(&metadata_temp, &metadata_bytes) {
        let _ = fs::remove_file(&image_temp);
        return Err(error);
    }
    if fs::symlink_metadata(&image_path).is_ok() || fs::symlink_metadata(&metadata_path).is_ok() {
        remove_cache_entry(&image_path, &metadata_path);
        if fs::symlink_metadata(&image_path).is_ok() || fs::symlink_metadata(&metadata_path).is_ok()
        {
            let _ = fs::remove_file(&image_temp);
            let _ = fs::remove_file(&metadata_temp);
            return Err(
                "Le chemin du cache d’aperçu est occupé par un élément non régulier.".into(),
            );
        }
    }
    if let Err(error) = fs::rename(&image_temp, &image_path) {
        let _ = fs::remove_file(&image_temp);
        let _ = fs::remove_file(&metadata_temp);
        return Err(format!("Écriture du cache d’aperçu impossible : {error}"));
    }
    if let Err(error) = fs::rename(&metadata_temp, &metadata_path) {
        let _ = fs::remove_file(&image_path);
        let _ = fs::remove_file(&metadata_temp);
        return Err(format!("Écriture de l’index du cache impossible : {error}"));
    }
    prune_thumbnail_cache(directory);
    Ok(())
}

fn write_new_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| format!("Création d’un fichier de cache impossible : {error}"))?;
    file.write_all(bytes).map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())
}

fn prune_thumbnail_cache(directory: &Path) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let mut thumbnails = Vec::new();
    let mut total = 0u64;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("webp")
            || !path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("thumb-"))
        {
            continue;
        }
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            continue;
        };
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            continue;
        }
        total = total.saturating_add(metadata.len());
        let modified = metadata.modified().ok();
        thumbnails.push((path, metadata.len(), modified));
    }
    thumbnails.sort_by_key(|entry| entry.2);
    while total > MAX_THUMBNAIL_CACHE_BYTES || thumbnails.len() > MAX_THUMBNAIL_CACHE_ENTRIES {
        let Some((image_path, bytes, _)) = thumbnails.first().cloned() else {
            break;
        };
        thumbnails.remove(0);
        let Some(stem) = image_path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let metadata_path = directory.join(format!("{stem}.json"));
        if fs::symlink_metadata(&image_path)
            .is_ok_and(|metadata| metadata.is_file() && !metadata.file_type().is_symlink())
        {
            let _ = fs::remove_file(&image_path);
            total = total.saturating_sub(bytes);
        }
        if fs::symlink_metadata(&metadata_path)
            .is_ok_and(|metadata| metadata.is_file() && !metadata.file_type().is_symlink())
        {
            let _ = fs::remove_file(metadata_path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_IMAGE_DIMENSION, MAX_LARGE_REQUEST_TIME, MAX_REMOTE_IMAGE_BYTES,
        MAX_SMALL_REQUEST_TIME, check_request_cancelled, html_attribute, is_public_ip,
        request_time_budget, validate_image_bytes, validate_image_dimensions,
        wait_for_dns_resolution, wait_for_worker_result, wikimedia_file_title,
    };
    use std::{
        io::Cursor,
        net::{IpAddr, Ipv4Addr, Ipv6Addr},
        sync::mpsc,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        thread,
        time::{Duration, Instant},
    };

    #[test]
    fn request_budget_is_bounded_and_cancel_guard_observes_project_switch() {
        assert_eq!(request_time_budget(8 * 1024 * 1024), MAX_SMALL_REQUEST_TIME);
        assert_eq!(
            request_time_budget(MAX_REMOTE_IMAGE_BYTES),
            MAX_LARGE_REQUEST_TIME
        );
        assert!(MAX_LARGE_REQUEST_TIME < Duration::from_secs(180));

        let cancelled = AtomicBool::new(false);
        assert!(check_request_cancelled(Some(&cancelled)).is_ok());
        cancelled.store(true, std::sync::atomic::Ordering::Release);
        assert!(check_request_cancelled(Some(&cancelled)).is_err());
    }

    #[test]
    fn dns_wait_exits_at_the_shared_request_deadline() {
        let (_sender, receiver) = mpsc::sync_channel(1);
        let deadline = Instant::now() + Duration::from_millis(25);
        let started = Instant::now();
        let error = wait_for_dns_resolution(receiver, None, deadline).unwrap_err();
        assert!(error.contains("résolution DNS"));
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn network_worker_wait_returns_promptly_after_project_switch() {
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let switch = thread::spawn(move || {
            thread::sleep(Duration::from_millis(20));
            worker_cancelled.store(true, Ordering::Release);
        });
        let (_sender, receiver) = mpsc::sync_channel::<Result<(), String>>(1);
        let started = Instant::now();
        let error = wait_for_worker_result(
            &receiver,
            Some(&cancelled),
            Instant::now() + Duration::from_secs(5),
            "requête fournisseur",
        )
        .unwrap_err();
        switch.join().unwrap();

        assert!(error.contains("annulé"));
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn full_image_validation_decodes_bytes_and_enforces_dimension_limits() {
        let image = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            2,
            3,
            image::Rgba([10, 20, 30, 255]),
        ));
        let mut encoded = Cursor::new(Vec::new());
        image
            .write_to(&mut encoded, image::ImageFormat::Png)
            .unwrap();
        let bytes = encoded.into_inner();
        assert_eq!(validate_image_bytes(&bytes, "image/png").unwrap(), (2, 3));

        let mut truncated = bytes;
        truncated.truncate(33);
        assert!(validate_image_bytes(&truncated, "image/png").is_err());
        assert!(validate_image_dimensions(MAX_IMAGE_DIMENSION + 1, 1).is_err());
        assert!(validate_image_dimensions(5_000, 5_000).is_err());
    }

    #[test]
    fn html_attribute_parser_handles_order_and_quoted_values() {
        assert_eq!(
            html_attribute(
                r#"<meta content='https://cdn.example/a.jpg' property="og:image">"#,
                "property"
            ),
            Some("og:image".into())
        );
        assert_eq!(
            html_attribute(
                r#"<meta content='https://cdn.example/a.jpg' property="og:image">"#,
                "content"
            ),
            Some("https://cdn.example/a.jpg".into())
        );
    }

    #[test]
    fn commons_file_page_title_is_decoded_without_guessing_asset_urls() {
        let url =
            url::Url::parse("https://commons.wikimedia.org/wiki/File:Lake_%C3%89vian.jpg").unwrap();
        assert_eq!(
            wikimedia_file_title(&url).as_deref(),
            Some("File:Lake Évian.jpg")
        );
    }

    #[test]
    fn resolver_rejects_private_and_documentation_addresses() {
        for address in [
            "127.0.0.1",
            "10.0.0.1",
            "169.254.1.2",
            "192.0.2.1",
            "224.0.0.1",
        ] {
            assert!(!is_public_ip(IpAddr::V4(address.parse().unwrap())));
        }
        assert!(!is_public_ip(IpAddr::V6(Ipv6Addr::LOCALHOST)));
        assert!(is_public_ip(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1))));
    }

    #[test]
    fn wikimedia_asset_hosts_allow_thumb_subdomain_for_previews_only() {
        use super::{Provider, RequestKind, resolve_source, validate_url};

        let thumb_url = "https://thumb.wikimedia.org/wikipedia/commons/thumb/1/11/Example.jpg/960px-Example.jpg";
        assert!(validate_url(Provider::Wikimedia, thumb_url, RequestKind::Asset).is_ok());

        let resolved = resolve_source(Provider::Wikimedia, thumb_url).unwrap();
        assert_eq!(resolved.preview_url.as_deref(), Some(thumb_url));
        assert_eq!(resolved.full_media_url, None);

        let full_url = "https://upload.wikimedia.org/wikipedia/commons/1/11/Example.jpg";
        let resolved_full = resolve_source(Provider::Wikimedia, full_url).unwrap();
        assert_eq!(resolved_full.full_media_url.as_deref(), Some(full_url));
    }
}
