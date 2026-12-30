//! Exécution de l'upload YouTube Data API v3 résumable + miniature + sous-titres `.srt`
//! et liaison automatique au `ChannelPlanStore` (Lot 3B).

use super::{
    MAX_CAPTIONS_BYTES, MAX_THUMBNAIL_BYTES, PublishError, PublishPrivacyStatus, PublishResult,
    YouTubeUploadReport, YouTubeUploadRequest, build_youtube_insert_metadata,
    channel_cef_session_id, oauth, youtube_studio_edit_url, youtube_watch_url,
};
use crate::channel_analytics::{
    AnalyticsPlatform, ChannelScope,
    google_api::{ensure_google_host, refusal},
};
use crate::channel_plan::store::ChannelPlanStore;
use reqwest::blocking::Client;
use serde_json::{Value, json};
use std::fs::File;
use std::path::Path;
use std::time::Duration;
use url::Url;

const RESUMABLE_VIDEOS_URL: &str =
    "https://www.googleapis.com/upload/youtube/v3/videos?uploadType=resumable&part=snippet,status";
const THUMBNAILS_SET_BASE_URL: &str =
    "https://www.googleapis.com/upload/youtube/v3/thumbnails/set";
const CAPTIONS_INSERT_URL: &str =
    "https://www.googleapis.com/upload/youtube/v3/captions?uploadType=multipart&part=snippet";

pub fn upload_video(
    channel_id: Option<&str>,
    req: &YouTubeUploadRequest,
) -> PublishResult<YouTubeUploadReport> {
    let target_channel = channel_id.or(req.channel_id.as_deref());
    let scope = ChannelScope::load(target_channel)?;
    scope.ensure_unlocked()?;
    scope.require(AnalyticsPlatform::Youtube)?;

    let video_path = Path::new(req.video_path.trim());
    if !video_path.is_file() {
        return Err(PublishError::invalid(format!(
            "Fichier vidéo introuvable : {}",
            video_path.display()
        )));
    }
    let video_len = std::fs::metadata(video_path)
        .map_err(|err| PublishError::invalid(format!("Lecture vidéo impossible : {err}")))?
        .len();
    if video_len == 0 {
        return Err(PublishError::invalid("Le fichier vidéo est vide."));
    }

    let (metadata, effective_privacy, publish_at) = build_youtube_insert_metadata(req)?;
    let access_token = oauth::access_token(&scope.channel.channel_id)?;

    let client = Client::builder()
        .timeout(Duration::from_secs(1800))
        .https_only(true)
        .user_agent("TrackContentDesktop")
        .build()
        .map_err(|err| PublishError::new("http_init_error", format!("Client HTTP : {err}")))?;

    let init_url = Url::parse(RESUMABLE_VIDEOS_URL)
        .map_err(|err| PublishError::new("invalid_url", err.to_string()))?;
    ensure_google_host(&init_url)?;

    let content_type = video_mime_type(video_path);
    let init_res = client
        .post(init_url)
        .bearer_auth(&access_token)
        .header("X-Upload-Content-Length", video_len.to_string())
        .header("X-Upload-Content-Type", content_type)
        .json(&metadata)
        .send()
        .map_err(|err| {
            PublishError::new(
                "network_error",
                format!("YouTube Data API v3 injoignable : {}", err.without_url()),
            )
        })?;
    let init_status = init_res.status().as_u16();
    let upload_location = init_res
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let init_body = init_res.text().unwrap_or_default();
    if !(200..300).contains(&init_status) {
        return Err(refusal("YouTube Data API v3", init_status, &init_body).into());
    }
    let session_url = Url::parse(
        upload_location
            .as_deref()
            .ok_or_else(|| {
                PublishError::new(
                    "missing_upload_location",
                    "YouTube n’a pas renvoyé d’en-tête Location pour la session résumable.",
                )
            })?,
    )
    .map_err(|err| PublishError::new("invalid_url", err.to_string()))?;
    ensure_google_host(&session_url)?;

    let file = File::open(video_path)
        .map_err(|err| PublishError::invalid(format!("Ouverture vidéo impossible : {err}")))?;
    let put_res = client
        .put(session_url)
        .bearer_auth(&access_token)
        .header("Content-Type", content_type)
        .header("Content-Length", video_len.to_string())
        .body(reqwest::blocking::Body::sized(file, video_len))
        .send()
        .map_err(|err| {
            PublishError::new(
                "network_error",
                format!("Échec du transfert vidéo vers YouTube : {}", err.without_url()),
            )
        })?;
    let put_status = put_res.status().as_u16();
    let put_body = put_res.text().unwrap_or_default();
    if !(200..300).contains(&put_status) {
        return Err(refusal("YouTube Data API v3", put_status, &put_body).into());
    }
    let uploaded: Value = serde_json::from_str(&put_body).map_err(|err| {
        PublishError::new(
            "invalid_json",
            format!("Réponse videos.insert invalide : {err}"),
        )
    })?;
    let video_id = uploaded
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            PublishError::new(
                "missing_video_id",
                "YouTube a accepté l’upload mais n’a pas renvoyé d’identifiant vidéo.",
            )
        })?
        .to_owned();

    let mut warnings = Vec::new();
    let mut thumbnail_uploaded = false;
    if let Some(thumb_raw) = req
        .thumbnail_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        match upload_thumbnail(&client, &access_token, &video_id, Path::new(thumb_raw)) {
            Ok(()) => thumbnail_uploaded = true,
            Err(err) => warnings.push(format!("Miniature non envoyée ({}) : {}", err.code, err.message)),
        }
    }

    let mut captions_uploaded = false;
    if let Some(srt_raw) = req
        .captions_srt_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let lang = req
            .captions_language
            .as_deref()
            .or(req.default_language.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("fr");
        let name = req
            .captions_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Sous-titres principaux");
        match upload_captions(&client, &access_token, &video_id, Path::new(srt_raw), lang, name) {
            Ok(()) => captions_uploaded = true,
            Err(err) => warnings.push(format!("Sous-titres non envoyés ({}) : {}", err.code, err.message)),
        }
    }

    let watch_url = youtube_watch_url(&video_id)?;
    let studio_edit_url = youtube_studio_edit_url(&video_id)?;

    let mut linked_item_id = None;
    let mut linked_item_status = None;
    if let Some(item_id) = req
        .item_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        match link_uploaded_video_to_plan_item(
            &scope.channel.channel_id,
            item_id,
            &video_id,
            &watch_url,
            effective_privacy,
            publish_at.is_some(),
        ) {
            Ok(status) => {
                linked_item_id = Some(item_id.to_owned());
                linked_item_status = Some(status);
            }
            Err(err) => warnings.push(format!(
                "Liaison Plan Chaîne ignorée ({}) : {}",
                err.code, err.message
            )),
        }
    }

    Ok(YouTubeUploadReport {
        channel_id: scope.channel.channel_id.clone(),
        external_video_id: video_id,
        watch_url,
        studio_edit_url,
        cef_session_id: channel_cef_session_id(&scope),
        effective_privacy_status: effective_privacy.as_str().to_owned(),
        publish_at,
        contains_synthetic_media: req.contains_synthetic_media,
        thumbnail_uploaded,
        captions_uploaded,
        linked_item_id,
        linked_item_status,
        warnings,
    })
}

fn upload_thumbnail(
    client: &Client,
    access_token: &str,
    video_id: &str,
    path: &Path,
) -> PublishResult<()> {
    if !path.is_file() {
        return Err(PublishError::invalid(format!(
            "Miniature introuvable : {}",
            path.display()
        )));
    }
    let meta = std::fs::metadata(path)
        .map_err(|err| PublishError::invalid(format!("Lecture miniature : {err}")))?;
    if meta.len() == 0 || meta.len() > MAX_THUMBNAIL_BYTES {
        return Err(PublishError::invalid(
            "La miniature doit faire entre 1 o et 2 Mio (limite YouTube).",
        ));
    }
    let bytes = std::fs::read(path)
        .map_err(|err| PublishError::invalid(format!("Lecture miniature : {err}")))?;
    let mime = match path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("png") => "image/png",
        _ => {
            return Err(PublishError::invalid(
                "Format miniature non supporté (attendu : .png ou .jpg).",
            ));
        }
    };
    let mut url = Url::parse(THUMBNAILS_SET_BASE_URL)
        .map_err(|err| PublishError::new("invalid_url", err.to_string()))?;
    url.query_pairs_mut()
        .append_pair("videoId", video_id)
        .append_pair("uploadType", "media");
    ensure_google_host(&url)?;

    let res = client
        .post(url)
        .bearer_auth(access_token)
        .header("Content-Type", mime)
        .body(bytes)
        .send()
        .map_err(|err| PublishError::new("network_error", err.without_url().to_string()))?;
    let status = res.status().as_u16();
    let body = res.text().unwrap_or_default();
    if (200..300).contains(&status) {
        Ok(())
    } else {
        Err(refusal("YouTube Data API v3 (thumbnails.set)", status, &body).into())
    }
}

pub fn build_multipart_related_caption_body(
    boundary: &str,
    video_id: &str,
    language: &str,
    name: &str,
    srt_bytes: &[u8],
) -> Vec<u8> {
    let snippet_json = json!({
        "snippet": {
            "videoId": video_id,
            "language": language,
            "name": name,
            "isDraft": false,
        }
    })
    .to_string();
    let mut body = Vec::with_capacity(snippet_json.len() + srt_bytes.len() + 256);
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{snippet_json}\r\n\
             --{boundary}\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(srt_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

fn upload_captions(
    client: &Client,
    access_token: &str,
    video_id: &str,
    path: &Path,
    language: &str,
    name: &str,
) -> PublishResult<()> {
    if !path.is_file() {
        return Err(PublishError::invalid(format!(
            "Fichier sous-titres introuvable : {}",
            path.display()
        )));
    }
    let meta = std::fs::metadata(path)
        .map_err(|err| PublishError::invalid(format!("Lecture sous-titres : {err}")))?;
    if meta.len() == 0 || meta.len() > MAX_CAPTIONS_BYTES {
        return Err(PublishError::invalid(
            "Le fichier sous-titres doit faire entre 1 o et 2 Mio.",
        ));
    }
    let srt_bytes = std::fs::read(path)
        .map_err(|err| PublishError::invalid(format!("Lecture sous-titres : {err}")))?;
    let url = Url::parse(CAPTIONS_INSERT_URL)
        .map_err(|err| PublishError::new("invalid_url", err.to_string()))?;
    ensure_google_host(&url)?;

    let boundary = format!("tc_yt_cap_{}", uuid::Uuid::new_v4().simple());
    let body = build_multipart_related_caption_body(&boundary, video_id, language, name, &srt_bytes);
    let res = client
        .post(url)
        .bearer_auth(access_token)
        .header("Content-Type", format!("multipart/related; boundary={boundary}"))
        .body(body)
        .send()
        .map_err(|err| PublishError::new("network_error", err.without_url().to_string()))?;
    let status = res.status().as_u16();
    let text = res.text().unwrap_or_default();
    if (200..300).contains(&status) {
        Ok(())
    } else {
        Err(refusal("YouTube Data API v3 (captions.insert)", status, &text).into())
    }
}

pub(crate) fn link_uploaded_video_to_plan_item_in(
    store: &mut ChannelPlanStore,
    channel_id: &str,
    item_id: &str,
    video_id: &str,
    watch_url: &str,
    privacy: PublishPrivacyStatus,
    is_scheduled: bool,
) -> PublishResult<String> {
    let item = store
        .get_item(Some(channel_id), item_id)
        .map_err(|err| PublishError::new(err.code, err.message))?;
    let next_status = if is_scheduled {
        "scheduled"
    } else if privacy == PublishPrivacyStatus::Public && item.linked_project_id.is_some() {
        "published"
    } else if item.linked_project_id.is_some() {
        "ready_to_publish"
    } else {
        item.status.as_str()
    };
    let updated = store
        .upsert_item(
            Some(channel_id),
            &json!({
                "itemId": item.item_id,
                "title": item.title,
                "publishedExternalId": video_id,
                "publishedUrl": watch_url,
                "status": next_status,
            }),
        )
        .map_err(|err| PublishError::new(err.code, err.message))?;
    Ok(updated.status)
}

fn link_uploaded_video_to_plan_item(
    channel_id: &str,
    item_id: &str,
    video_id: &str,
    watch_url: &str,
    privacy: PublishPrivacyStatus,
    is_scheduled: bool,
) -> PublishResult<String> {
    let mut store = ChannelPlanStore::open()
        .map_err(|err| PublishError::new(err.code, err.message))?;
    link_uploaded_video_to_plan_item_in(
        &mut store,
        channel_id,
        item_id,
        video_id,
        watch_url,
        privacy,
        is_scheduled,
    )
}

fn video_mime_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("mov") => "video/quicktime",
        Some("webm") => "video/webm",
        Some("mkv") => "video/x-matroska",
        _ => "video/mp4",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn multipart_related_caption_body_contains_metadata_and_srt_payload() {
        let srt = b"1\n00:00:00,000 --> 00:00:02,000\nBonjour\n";
        let bytes = build_multipart_related_caption_body(
            "b123",
            "dQw4w9WgXcQ",
            "fr",
            "FR Principal",
            srt,
        );
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.contains("--b123\r\nContent-Type: application/json; charset=UTF-8"));
        assert!(text.contains("\"videoId\":\"dQw4w9WgXcQ\""));
        assert!(text.contains("\"language\":\"fr\""));
        assert!(text.contains("Bonjour"));
        assert!(text.ends_with("--b123--\r\n"));
    }

    #[test]
    fn scheduled_upload_links_channel_plan_without_future_published_at_ms() {
        let dir = std::env::temp_dir().join(format!("tc-pub-link-{}", Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut store = ChannelPlanStore::from_path(&dir).expect("isolated plan store");
        let item = store
            .upsert_item(
                None,
                &json!({ "title": "Épisode programmé", "status": "approved" }),
            )
            .expect("item");
        let status = link_uploaded_video_to_plan_item_in(
            &mut store,
            &item.channel_id,
            &item.item_id,
            "dQw4w9WgXcQ",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            PublishPrivacyStatus::Private,
            true,
        )
        .expect("link scheduled");
        assert_eq!(status, "scheduled");
        let reloaded = store.get_item(Some(&item.channel_id), &item.item_id).unwrap();
        assert_eq!(reloaded.published_external_id.as_deref(), Some("dQw4w9WgXcQ"));
        assert_eq!(reloaded.published_at_ms, None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
