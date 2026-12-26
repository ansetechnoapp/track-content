//! Lecture d’un lien vidéo TikTok, sans clé ni compte.
//!
//! Le lien prouve seul le compte, l’identifiant et la date. La réponse oEmbed ne garantit
//! ni titre, ni auteur, ni miniature, et répond aussi pour une vidéo absente
//! (<https://developers.tiktok.com/doc/embed-videos/>) : elle complète, sans jamais bloquer.

use super::{RadarError, RadarResult};
use reqwest::blocking::Client;
use reqwest::redirect::Policy;
use serde_json::Value;
use std::time::Duration;
use url::Url;

pub const TIKTOK_OEMBED_ENDPOINT: &str = "https://www.tiktok.com/oembed";
const VIDEO_HOSTS: [&str; 3] = ["www.tiktok.com", "tiktok.com", "m.tiktok.com"];
const SHORT_LINK_HOSTS: [&str; 2] = ["vm.tiktok.com", "vt.tiktok.com"];
/// Ouverture du service dont TikTok a repris les comptes ; rien n’a pu être publié avant.
const FIRST_VIDEO_MS: i64 = 1_388_534_400_000;

/// Vidéo désignée par `https://www.tiktok.com/@compte/video/<id>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TikTokVideoLink {
    pub canonical_url: String,
    pub video_id: String,
    pub handle: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TikTokMetadata {
    pub title: Option<String>,
    pub author_name: Option<String>,
    pub thumbnail_url: Option<String>,
}

pub fn is_tiktok_url(raw_url: &str) -> bool {
    Url::parse(raw_url.trim()).is_ok_and(|url| {
        url.host_str()
            .is_some_and(|host| VIDEO_HOSTS.contains(&host) || SHORT_LINK_HOSTS.contains(&host))
    })
}

pub fn is_video_id(value: &str) -> bool {
    value.len() >= 8
        && value.bytes().all(|byte| byte.is_ascii_digit())
        && value.parse::<u64>().is_ok()
}

/// Seul un lien complet vers TikTok est accepté : aucun autre hôte n’est jamais contacté.
pub fn parse_video_url(raw_url: &str) -> RadarResult<TikTokVideoLink> {
    let invalid = || {
        RadarError::new(
            "invalid_tiktok_url",
            "Colle le lien complet de la vidéo : https://www.tiktok.com/@compte/video/….",
        )
    };
    let url = Url::parse(raw_url.trim()).map_err(|_| invalid())?;
    let host = url.host_str().unwrap_or_default();
    let segments: Vec<&str> = url
        .path_segments()
        .map(|segments| segments.filter(|segment| !segment.is_empty()).collect())
        .unwrap_or_default();
    if SHORT_LINK_HOSTS.contains(&host)
        || (VIDEO_HOSTS.contains(&host) && segments.first() == Some(&"t"))
    {
        return Err(RadarError::new(
            "short_tiktok_url",
            "Un lien court TikTok ne désigne pas la vidéo : ouvre-le, puis copie l’adresse complète.",
        ));
    }
    if url.scheme() != "https"
        || !VIDEO_HOSTS.contains(&host)
        || url.port().is_some()
        || !url.username().is_empty()
    {
        return Err(invalid());
    }
    let [account, "video", video_id] = segments[..] else {
        return Err(invalid());
    };
    let handle = account.strip_prefix('@').filter(|handle| is_handle(handle)).ok_or_else(invalid)?;
    if !is_video_id(video_id) {
        return Err(invalid());
    }
    Ok(TikTokVideoLink {
        canonical_url: format!("https://www.tiktok.com/@{handle}/video/{video_id}"),
        video_id: video_id.to_owned(),
        handle: handle.to_owned(),
    })
}

fn is_handle(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.'))
}

/// Les 32 bits de poids fort d’un identifiant donnent sa création, en secondes. TikTok ne
/// documente pas cette règle : hors de la vie du service, la date reste inconnue.
pub fn created_at_ms(video_id: &str, now_ms: i64) -> Option<i64> {
    let seconds = i64::try_from(video_id.parse::<u64>().ok()? >> 32).ok()?;
    let created_at_ms = seconds.checked_mul(1_000)?;
    (FIRST_VIDEO_MS..=now_ms).contains(&created_at_ms).then_some(created_at_ms)
}

pub fn fetch_metadata(link: &TikTokVideoLink) -> RadarResult<TikTokMetadata> {
    let unavailable = |error: reqwest::Error| {
        RadarError::new("network_error", format!("TikTok ne répond pas : {error}"))
    };
    let response = Client::builder()
        .timeout(Duration::from_secs(8))
        .redirect(Policy::none())
        .build()
        .and_then(|client| {
            client
                .get(TIKTOK_OEMBED_ENDPOINT)
                .query(&[("url", link.canonical_url.as_str())])
                .send()
        })
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(unavailable)?;
    parse_metadata(&response.text().map_err(unavailable)?)
}

pub fn parse_metadata(body: &str) -> RadarResult<TikTokMetadata> {
    let payload: Value = serde_json::from_str(body).map_err(|error| {
        RadarError::new("invalid_oembed_json", format!("Réponse TikTok illisible : {error}"))
    })?;
    let text = |key: &str| {
        payload
            .get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    Ok(TikTokMetadata {
        title: text("title"),
        author_name: text("author_name"),
        thumbnail_url: text("thumbnail_url").filter(|url| url.starts_with("https://")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "7345678901234567890";

    #[test]
    fn a_full_link_gives_the_account_and_the_video() {
        for url in [
            format!("https://www.tiktok.com/@bench.lab_1/video/{ID}?is_from_webapp=1&lang=fr"),
            format!(" https://m.tiktok.com/@bench.lab_1/video/{ID}/ "),
        ] {
            let link = parse_video_url(&url).expect(&url);
            assert_eq!(link.canonical_url, format!("https://www.tiktok.com/@bench.lab_1/video/{ID}"));
            assert_eq!((link.video_id.as_str(), link.handle.as_str()), (ID, "bench.lab_1"));
        }
    }

    #[test]
    fn other_hosts_paths_and_identifiers_are_refused() {
        for url in [
            format!("https://evil.example.com/@a/video/{ID}"),
            format!("https://www.tiktok.com.evil.example/@a/video/{ID}"),
            format!("https://www.tiktok.com@evil.example/@a/video/{ID}"),
            format!("https://www.tiktok.com:8443/@a/video/{ID}"),
            format!("http://www.tiktok.com/@a/video/{ID}"),
            format!("https://www.tiktok.com/redirect/@a/video/{ID}"),
            format!("https://www.tiktok.com/@a/video/{ID}/comments"),
            format!("https://www.tiktok.com/@/video/{ID}"),
            format!("https://www.tiktok.com/@a%2Fb/video/{ID}"),
            "https://www.tiktok.com/@a/video/123".to_owned(),
            "https://www.tiktok.com/@a/video/99999999999999999999".to_owned(),
            "https://www.tiktok.com/@a".to_owned(),
        ] {
            assert_eq!(parse_video_url(&url).unwrap_err().code, "invalid_tiktok_url", "{url}");
        }
        for url in ["https://vm.tiktok.com/ZMabc/", "https://www.tiktok.com/t/ZTabc/"] {
            assert_eq!(parse_video_url(url).unwrap_err().code, "short_tiktok_url", "{url}");
            assert!(is_tiktok_url(url));
        }
        assert!(!is_tiktok_url("https://www.youtube.com/watch?v=video000001"));
    }

    #[test]
    fn the_date_comes_from_the_identifier_or_stays_unknown() {
        // Exemple de la documentation TikTok, publié le 27 juillet 2019.
        let now = 1_767_000_000_000;
        assert_eq!(created_at_ms("6718335390845095173", now), Some(1_564_234_353_000));
        assert_eq!(created_at_ms("12345678", now), None);
        assert_eq!(created_at_ms("18446744073709551615", now), None);
    }

    #[test]
    fn a_reply_without_title_author_or_thumbnail_is_normal() {
        // Champs documentés par TikTok, relus sur la réponse réelle du 26/12/2026.
        let current = r#"{"version":"1.0","type":"video","width":"325","height":"578",
            "html":"<iframe></iframe>","provider_url":"https://www.tiktok.com",
            "provider_name":"TikTok","embed_product_id":"6718335390845095173","embed_type":"video"}"#;
        assert_eq!(parse_metadata(current).unwrap(), TikTokMetadata::default());
        let complete = parse_metadata(
            r#"{"title":" Test 30 s ","author_name":"BenchLab","thumbnail_url":"https://p16.example/t.jpg"}"#,
        )
        .unwrap();
        assert_eq!(complete.title.as_deref(), Some("Test 30 s"));
        assert_eq!(complete.author_name.as_deref(), Some("BenchLab"));
        assert!(complete.thumbnail_url.is_some());
        let unsafe_thumbnail = parse_metadata(r#"{"thumbnail_url":"http://p16.example/t.jpg"}"#);
        assert_eq!(unsafe_thumbnail.unwrap().thumbnail_url, None);
        assert!(parse_metadata("<html>").is_err());
    }
}
