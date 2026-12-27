//! Parseurs déterministes et clients réseau YouTube.
//!
//! Toutes les fonctions de parsing et de calcul sont pures, testables
//! hors-ligne. Seules les fonctions `fetch_*` / `search_*` touchent le réseau
//! (`reqwest::blocking`, délai 12 s) et ne sont jamais appelées par les tests.

use super::{RadarError, RadarResult};
use serde_json::Value;
use std::time::Duration;
use url::Url;

const RSS_BASE: &str = "https://www.youtube.com/feeds/videos.xml?channel_id=";
const YOUTUBE_HOSTS: [&str; 4] = [
    "youtube.com",
    "www.youtube.com",
    "m.youtube.com",
    "music.youtube.com",
];

const SOCIAL_DOMAINS: [&str; 8] = [
    "youtube.com",
    "youtu.be",
    "twitter.com",
    "x.com",
    "instagram.com",
    "tiktok.com",
    "discord.gg",
    "linkedin.com",
];

const SPONSOR_SIGNALS: [&str; 12] = [
    "sponsor",
    "partenaire",
    "code promo",
    "merci à",
    "merci a",
    "grâce à",
    "grace a",
    "soutenu par",
    "sponsored by",
    "use code",
    "code ",
    "partner",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoRef {
    pub video_id: String,
    pub url_is_short: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelRefInput {
    pub youtube_channel_id: Option<String>,
    pub handle: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedFeedVideo {
    pub youtube_video_id: String,
    pub creator_title: String,
    pub title: String,
    pub published_at_ms: i64,
    pub description: String,
    pub thumbnail_url: String,
    pub view_count: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedChannel {
    pub youtube_channel_id: String,
    pub title: String,
    pub handle: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OEmbedMeta {
    pub title: String,
    pub author_name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VideoDetail {
    pub youtube_video_id: String,
    pub title: String,
    pub description: String,
    pub published_at_ms: i64,
    pub duration_sec: u32,
    pub view_count: i64,
    pub like_count: i64,
    pub comment_count: i64,
    pub thumbnail_url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelDetail {
    pub youtube_channel_id: String,
    pub title: String,
    pub avatar_url: String,
    pub subscriber_count: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchVideoRef {
    pub youtube_video_id: String,
    pub youtube_channel_id: String,
}

fn is_valid_video_id(value: &str) -> bool {
    value.len() == 11
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

fn is_valid_channel_id(value: &str) -> bool {
    value.len() == 24
        && value.starts_with("UC")
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

fn normalized_handle(value: &str) -> Option<String> {
    let handle = value.trim().trim_start_matches('@').trim();
    if handle.is_empty()
        || handle.chars().count() > 64
        || handle
            .bytes()
            .any(|byte| byte.is_ascii_whitespace() || matches!(byte, b'/' | b'?' | b'#'))
    {
        return None;
    }
    Some(handle.to_owned())
}

/// Extrait l'identifiant d'une vidéo YouTube depuis une URL ou un identifiant brut.
pub fn extract_youtube_video_id(input: &str) -> Option<VideoRef> {
    let trimmed = input.trim();
    if is_valid_video_id(trimmed) {
        return Some(VideoRef {
            video_id: trimmed.to_owned(),
            url_is_short: false,
        });
    }
    let parsed = Url::parse(trimmed).ok()?;
    let host = parsed.host_str()?.trim_start_matches("www.").to_owned();
    if host == "youtu.be" {
        let id = parsed.path().trim_start_matches('/').split('/').next()?;
        return is_valid_video_id(id).then(|| VideoRef {
            video_id: id.to_owned(),
            url_is_short: false,
        });
    }
    if !YOUTUBE_HOSTS.contains(&parsed.host_str()?) {
        return None;
    }
    let segments = parsed
        .path_segments()
        .map(|segments| segments.filter(|part| !part.is_empty()).collect::<Vec<_>>())
        .unwrap_or_default();
    match segments.first().copied() {
        Some("watch") => {
            let id = parsed
                .query_pairs()
                .find(|(key, _)| key == "v")
                .map(|(_, value)| value.into_owned())?;
            is_valid_video_id(&id).then_some(VideoRef {
                video_id: id,
                url_is_short: false,
            })
        }
        Some("shorts") | Some("embed") | Some("live") => {
            let id = segments.get(1)?;
            let is_short = parsed.path().contains("/shorts/");
            is_valid_video_id(id).then(|| VideoRef {
                video_id: (*id).to_owned(),
                url_is_short: is_short,
            })
        }
        _ => None,
    }
}

/// Parse une référence de chaîne : identifiant `UC...`, URL `/channel/UC...`, URL `/@handle` ou `@handle`.
pub fn parse_channel_reference(input: &str) -> RadarResult<ChannelRefInput> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(RadarError::new(
            "invalid_channel_reference",
            "La référence de chaîne YouTube est vide.",
        ));
    }
    if is_valid_channel_id(trimmed) {
        return Ok(ChannelRefInput {
            youtube_channel_id: Some(trimmed.to_owned()),
            handle: String::new(),
        });
    }
    if trimmed.starts_with('@') {
        let handle = normalized_handle(trimmed).ok_or_else(|| {
            RadarError::new("invalid_channel_reference", "Le handle YouTube est invalide.")
        })?;
        return Ok(ChannelRefInput {
            youtube_channel_id: None,
            handle,
        });
    }
    let parsed = Url::parse(trimmed).map_err(|_| {
        RadarError::new(
            "invalid_channel_reference",
            "La référence doit être un identifiant UC..., une URL YouTube ou un @handle.",
        )
    })?;
    let Some(host) = parsed.host_str() else {
        return Err(RadarError::new(
            "invalid_channel_reference",
            "Seules les URL youtube.com sont acceptées pour une chaîne.",
        ));
    };
    if !YOUTUBE_HOSTS.contains(&host) {
        return Err(RadarError::new(
            "invalid_channel_reference",
            "Seules les URL youtube.com sont acceptées pour une chaîne.",
        ));
    }
    let segments = parsed
        .path_segments()
        .map(|segments| segments.filter(|part| !part.is_empty()).collect::<Vec<_>>())
        .unwrap_or_default();
    match segments.first().copied() {
        Some("channel") => {
            let id = segments.get(1).copied().unwrap_or_default();
            if !is_valid_channel_id(id) {
                return Err(RadarError::new(
                    "invalid_channel_reference",
                    "L’identifiant de chaîne YouTube doit commencer par UC et compter 24 caractères.",
                ));
            }
            Ok(ChannelRefInput {
                youtube_channel_id: Some(id.to_owned()),
                handle: String::new(),
            })
        }
        Some(segment) if segment.starts_with('@') => {
            let handle = normalized_handle(segment).ok_or_else(|| {
                RadarError::new(
                    "invalid_channel_reference",
                    "Le handle YouTube est invalide.",
                )
            })?;
            Ok(ChannelRefInput {
                youtube_channel_id: None,
                handle,
            })
        }
        _ => Err(RadarError::new(
            "invalid_channel_reference",
            "URL de chaîne YouTube non reconnue.",
        )),
    }
}

fn decode_entities(raw: &str) -> String {
    let mut output = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(index) = rest.find('&') {
        output.push_str(&rest[..index]);
        let tail = &rest[index..];
        let Some(end) = tail.find(';') else {
            output.push_str(tail);
            return output;
        };
        let entity = &tail[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|value| value.parse::<u32>().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(character) => output.push(character),
            None => output.push_str(&tail[..=end]),
        }
        rest = &tail[end + 1..];
    }
    output.push_str(rest);
    output
}

fn element_text(entry: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = entry.find(&open)? + open.len();
    let end = entry[start..].find(&close)? + start;
    Some(decode_entities(&entry[start..end]))
}

fn attribute_value(entry: &str, tag: &str, attribute: &str) -> Option<String> {
    let start = entry.find(tag)? + tag.len();
    let window = &entry[start..];
    let quote_open = format!("{attribute}=\"");
    let attribute_start = window.find(&quote_open)? + quote_open.len();
    let value_end = window[attribute_start..].find('"')? + attribute_start;
    Some(decode_entities(&window[attribute_start..value_end]))
}

/// Parse le flux Atom officiel `feeds/videos.xml` en Rust pur.
pub fn parse_youtube_rss_feed(xml: &str) -> Vec<ParsedFeedVideo> {
    let mut videos = Vec::new();
    let mut cursor = 0;
    while let Some(open) = xml[cursor..].find("<entry>") {
        let entry_start = cursor + open + "<entry>".len();
        let Some(close) = xml[entry_start..].find("</entry>") else {
            break;
        };
        let entry = &xml[entry_start..entry_start + close];
        cursor = entry_start + close;
        let Some(youtube_video_id) = element_text(entry, "yt:videoId") else {
            continue;
        };
        if !is_valid_video_id(&youtube_video_id) {
            continue;
        }
        let thumbnail = attribute_value(entry, "<media:thumbnail", "url").unwrap_or_else(|| {
            format!("https://i.ytimg.com/vi/{youtube_video_id}/hqdefault.jpg")
        });
        videos.push(ParsedFeedVideo {
            youtube_video_id: youtube_video_id.clone(),
            creator_title: element_text(entry, "name").unwrap_or_default(),
            title: element_text(entry, "title").unwrap_or_default(),
            published_at_ms: element_text(entry, "published")
                .map(|raw| parse_rfc3339_ms(&raw))
                .unwrap_or_default(),
            description: element_text(entry, "media:description").unwrap_or_default(),
            thumbnail_url: thumbnail,
            view_count: attribute_value(entry, "<media:statistics", "views")
                .and_then(|raw| raw.parse::<i64>().ok())
                .unwrap_or_default(),
        });
    }
    videos
}

fn parse_rfc3339_ms(raw: &str) -> i64 {
    time::OffsetDateTime::parse(
        raw.trim(),
        &time::format_description::well_known::Rfc3339,
    )
    .map(|value| value.unix_timestamp().saturating_mul(1000))
    .unwrap_or_default()
}

/// Parse une durée ISO 8601 `PT#H#M#S` en secondes.
pub fn parse_iso8601_duration_sec(raw: &str) -> u32 {
    let trimmed = raw.trim();
    let Some(body) = trimmed
        .strip_prefix("PT")
        .or_else(|| trimmed.strip_prefix("pt"))
    else {
        return 0;
    };
    let mut total = 0u32;
    let mut current = 0u32;
    let mut has_digit = false;
    for character in body.chars() {
        if let Some(digit) = character.to_digit(10) {
            current = current.saturating_mul(10).saturating_add(digit);
            has_digit = true;
            continue;
        }
        match character.to_ascii_uppercase() {
            'H' => total = total.saturating_add(current.saturating_mul(3600)),
            'M' => total = total.saturating_add(current.saturating_mul(60)),
            'S' => total = total.saturating_add(current),
            _ => return 0,
        }
        current = 0;
        has_digit = false;
    }
    if has_digit { 0 } else { total }
}

/// Détecte un Short : durée <= 60 s, chemin `/shorts/` ou tag `#shorts`.
pub fn detect_is_short(duration_sec: u32, video_url: &str, title: &str) -> bool {
    (duration_sec > 0 && duration_sec <= 60)
        || video_url.contains("/shorts/")
        || title.to_ascii_lowercase().contains("#shorts")
}

/// Médiane des vues (plus robuste qu'une moyenne face à une vidéo virale isolée).
pub fn compute_median_views(views: &[i64]) -> f64 {
    if views.is_empty() {
        return 0.0;
    }
    let mut sorted = views.to_vec();
    sorted.sort_unstable();
    let middle = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        (sorted[middle - 1] as f64 + sorted[middle] as f64) / 2.0
    } else {
        sorted[middle] as f64
    }
}

fn is_social_domain(candidate: &str) -> bool {
    let host = candidate.trim_start_matches("www.");
    SOCIAL_DOMAINS.iter().any(|domain| {
        host == *domain || host.ends_with(&format!(".{domain}"))
    })
}

fn looks_like_domain(token: &str) -> Option<String> {
    let host = token
        .trim_matches(|character: char| {
            !character.is_ascii_alphanumeric() && !matches!(character, '.' | '-' | '_')
        })
        .trim_start_matches("www.");
    let (_, tld) = host.rsplit_once('.')?;
    if host.contains("..") || !(2..=12).contains(&tld.len()) {
        return None;
    }
    if !tld.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        return None;
    }
    if !host
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
    {
        return None;
    }
    Some(host.to_ascii_lowercase())
}

fn is_sponsor_line(line: &str) -> bool {
    let lower = line.to_lowercase();
    SPONSOR_SIGNALS.iter().any(|signal| lower.contains(signal))
}

fn domain_from_token(token: &str) -> Option<String> {
    let token = token.trim_matches(|character: char| {
        !character.is_alphanumeric() && !matches!(character, '.' | '-' | '_' | ':' | '/' | '?')
    });
    let parsed = Url::parse(token)
        .or_else(|_| Url::parse(&format!("https://{token}")))
        .ok();
    parsed
        .and_then(|url| url.host_str().map(str::to_ascii_lowercase))
        .filter(|host| host.contains('.'))
        .or_else(|| looks_like_domain(token))
}

/// Extrait des indices de sponsors depuis une description YouTube.
pub fn extract_sponsor_hints(description: &str) -> Vec<String> {
    let mut hints: Vec<String> = Vec::new();
    let mut push = |candidate: String| {
        let normalized = candidate.trim().trim_matches(|character: char| {
            !character.is_alphanumeric() && !matches!(character, '.' | '-')
        });
        if normalized.chars().count() < 3 || is_social_domain(normalized) {
            return;
        }
        let key = normalized.to_lowercase();
        if hints
            .iter()
            .any(|existing| existing.to_lowercase().starts_with(&key))
        {
            return;
        }
        if hints.len() < 5 {
            hints.push(normalized.to_owned());
        }
    };
    for line in description.lines() {
        if !is_sponsor_line(line) {
            continue;
        }
        let lower = line.to_lowercase();
        for marker in [
            "merci à",
            "merci a",
            "soutenu par",
            "sponsored by",
            "sponsorisé par",
            "sponsorise par",
            "partenaire",
            "grâce à",
            "grace a",
            "use code",
            "code promo",
            "code ",
            "partner",
        ] {
            if let Some(index) = lower.find(marker) {
                let Some(tail) = line.get(index + marker.len()..) else {
                    continue;
                };
                if let Some(word) = tail.split_whitespace().find(|word| {
                    let cleaned: String = word
                        .chars()
                        .filter(|character| character.is_alphanumeric() || matches!(character, '.' | '-'))
                        .collect();
                    !cleaned.is_empty()
                        && !word.contains("://")
                        && !(marker == "code " && cleaned.eq_ignore_ascii_case("promo"))
                }) {
                    let cleaned: String = word
                        .chars()
                        .filter(|character| {
                            character.is_alphanumeric() || matches!(character, '.' | '-')
                        })
                        .collect();
                    if cleaned.chars().count() >= 3 {
                        push(cleaned);
                    }
                }
            }
        }
        for token in line.split_whitespace() {
            if let Some(domain) = domain_from_token(token) {
                push(domain);
            }
        }
    }
    hints
}

fn http_client() -> RadarResult<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
             (KHTML, like Gecko) TrackContentDesktop/1.0 Safari/537.36",
        )
        .build()
        .map_err(|error| {
            RadarError::new(
                "network_error",
                format!("Impossible de préparer le client HTTP YouTube : {error}"),
            )
        })
}

fn get_text(url: &str) -> RadarResult<(u16, String)> {
    let response = http_client()?.get(url).send().map_err(|error| {
        RadarError::new(
            "network_error",
            format!("Requête YouTube impossible ({url}) : {error}"),
        )
    })?;
    let status = response.status().as_u16();
    let body = response.text().map_err(|error| {
        RadarError::new(
            "network_error",
            format!("Réponse YouTube illisible ({url}) : {error}"),
        )
    })?;
    Ok((status, body))
}

pub fn fetch_rss_feed(youtube_channel_id: &str) -> RadarResult<Vec<ParsedFeedVideo>> {
    let (status, body) = get_text(&format!("{RSS_BASE}{youtube_channel_id}"))?;
    if !(200..300).contains(&status) {
        return Err(RadarError::new(
            "network_error",
            format!("Le flux RSS YouTube a répondu avec le statut {status}."),
        ));
    }
    Ok(parse_youtube_rss_feed(&body))
}

pub fn resolve_channel_handle(handle: &str) -> RadarResult<ResolvedChannel> {
    let handle = normalized_handle(handle).ok_or_else(|| {
        RadarError::new("invalid_channel_reference", "Le handle YouTube est invalide.")
    })?;
    let url = format!("https://www.youtube.com/@{handle}");
    let (status, html) = get_text(&url)?;
    if !(200..300).contains(&status) {
        return Err(RadarError::new(
            "network_error",
            format!("La page YouTube @{handle} a répondu avec le statut {status}."),
        ));
    }
    let youtube_channel_id = extract_between(&html, "\"externalId\":\"", "\"")
        .or_else(|| {
            let marker = "channel_id=UC";
            let index = html.find(marker)?;
            let tail = &html[index + "channel_id=".len()..];
            let id: String = tail.chars().take(24).collect();
            is_valid_channel_id(&id).then_some(id)
        })
        .filter(|id| is_valid_channel_id(id))
        .ok_or_else(|| {
            RadarError::new(
                "channel_not_found",
                format!("Impossible de résoudre l’identifiant de la chaîne @{handle}."),
            )
        })?;
    let title = extract_between(&html, "<meta property=\"og:title\" content=\"", "\"")
        .unwrap_or_else(|| format!("@{handle}"));
    Ok(ResolvedChannel {
        youtube_channel_id,
        title: decode_entities(&title),
        handle,
    })
}

fn extract_between(haystack: &str, start: &str, end: &str) -> Option<String> {
    let index = haystack.find(start)? + start.len();
    let tail = &haystack[index..];
    let stop = tail.find(end)?;
    Some(tail[..stop].to_owned())
}

pub fn fetch_oembed(video_url: &str) -> RadarResult<OEmbedMeta> {
    let encoded = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("url", video_url)
        .append_pair("format", "json")
        .finish();
    let (status, body) = get_text(&format!("https://www.youtube.com/oembed?{encoded}"))?;
    if !(200..300).contains(&status) {
        return Err(RadarError::new(
            "network_error",
            format!("oEmbed YouTube indisponible (statut {status})."),
        ));
    }
    let value: Value = serde_json::from_str(&body).map_err(|error| {
        RadarError::new(
            "network_error",
            format!("Réponse oEmbed illisible : {error}"),
        )
    })?;
    Ok(OEmbedMeta {
        title: string_at(&value, "/title"),
        author_name: string_at(&value, "/author_name"),
    })
}

fn string_at(value: &Value, pointer: &str) -> String {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum YouTubeAuth {
    ApiKey(String),
    OAuthBearer(String),
}

/// Sélectionne l'authentification YouTube effective (fonction pure).
/// Si un jeton OAuth existait mais a échoué au rafraîchissement sans clé API de secours,
/// remonte une erreur explicite invitant à reconnecter YouTube.
pub fn select_youtube_auth(
    oauth_present: bool,
    refreshed_token: Option<String>,
    api_key: Option<String>,
) -> RadarResult<Option<YouTubeAuth>> {
    if let Some(token) = refreshed_token.filter(|value| !value.trim().is_empty()) {
        return Ok(Some(YouTubeAuth::OAuthBearer(token)));
    }
    if let Some(key) = api_key.filter(|value| !value.trim().is_empty()) {
        return Ok(Some(YouTubeAuth::ApiKey(key)));
    }
    if oauth_present {
        return Err(RadarError::new(
            "youtube_oauth_expired",
            "Session OAuth YouTube expirée ou révoquée : reconnectez YouTube dans Paramètres → Connexions & Clés API.",
        ));
    }
    Ok(None)
}

/// Construit l'URL et l'éventuel en-tête Authorization pour YouTube Data API v3 (fonction pure).
pub fn build_youtube_api_request_parts(auth: &YouTubeAuth, path: &str) -> (String, Option<String>) {
    match auth {
        YouTubeAuth::OAuthBearer(token) => (
            format!("https://www.googleapis.com/youtube/v3/{path}"),
            Some(format!("Bearer {token}")),
        ),
        YouTubeAuth::ApiKey(api_key) => {
            let separator = if path.contains('?') { '&' } else { '?' };
            (
                format!("https://www.googleapis.com/youtube/v3/{path}{separator}key={api_key}"),
                None,
            )
        }
    }
}

fn api_get(auth: &YouTubeAuth, path: &str) -> RadarResult<Value> {
    let (url, auth_header) = build_youtube_api_request_parts(auth, path);
    let mut request = http_client()?.get(&url);
    if let Some(header) = auth_header {
        request = request.header("Authorization", header);
    }
    let response = request.send().map_err(|error| {
        RadarError::new(
            "network_error",
            format!("Appel YouTube Data v3 impossible : {}", error.without_url()),
        )
    })?;
    let status = response.status().as_u16();
    let body = response.text().map_err(|error| {
        RadarError::new(
            "network_error",
            format!("Réponse YouTube Data v3 illisible : {}", error.without_url()),
        )
    })?;
    if !(200..300).contains(&status) {
        let reason = serde_json::from_str::<Value>(&body)
            .ok()
            .and_then(|value| {
                value
                    .pointer("/error/errors/0/reason")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_default();
        let code = match reason.as_str() {
            "keyInvalid" | "badRequest" => "youtube_api_key_invalid",
            "quotaExceeded" | "dailyLimitExceeded" => "youtube_api_quota",
            _ => "network_error",
        };
        return Err(RadarError::new(
            code,
            format!("YouTube Data v3 a refusé la requête (statut {status}{}{reason}).", if reason.is_empty() { "" } else { " : " }),
        ));
    }
    serde_json::from_str(&body).map_err(|error| {
        RadarError::new(
            "network_error",
            format!("Réponse YouTube Data v3 illisible : {error}"),
        )
    })
}

pub fn fetch_video_details(auth: &YouTubeAuth, ids: &[String]) -> RadarResult<Vec<VideoDetail>> {
    let mut details = Vec::new();
    for chunk in ids.chunks(50) {
        if chunk.is_empty() {
            continue;
        }
        let joined = chunk.join(",");
        let value = api_get(
            auth,
            &format!("videos?part=contentDetails,statistics,snippet&id={joined}"),
        )?;
        let Some(items) = value.get("items").and_then(Value::as_array) else {
            continue;
        };
        for item in items {
            let youtube_video_id = string_at(item, "/id");
            if !is_valid_video_id(&youtube_video_id) {
                continue;
            }
            details.push(VideoDetail {
                youtube_video_id,
                title: string_at(item, "/snippet/title"),
                description: string_at(item, "/snippet/description"),
                published_at_ms: parse_rfc3339_ms(&string_at(item, "/snippet/publishedAt")),
                duration_sec: parse_iso8601_duration_sec(&string_at(
                    item,
                    "/contentDetails/duration",
                )),
                view_count: item
                    .pointer("/statistics/viewCount")
                    .and_then(Value::as_str)
                    .and_then(|raw| raw.parse().ok())
                    .unwrap_or_default(),
                like_count: item
                    .pointer("/statistics/likeCount")
                    .and_then(Value::as_str)
                    .and_then(|raw| raw.parse().ok())
                    .unwrap_or_default(),
                comment_count: item
                    .pointer("/statistics/commentCount")
                    .and_then(Value::as_str)
                    .and_then(|raw| raw.parse().ok())
                    .unwrap_or_default(),
                thumbnail_url: string_at(item, "/snippet/thumbnails/high/url"),
            });
        }
    }
    Ok(details)
}

pub fn fetch_channel_details(auth: &YouTubeAuth, ids: &[String]) -> RadarResult<Vec<ChannelDetail>> {
    let mut details = Vec::new();
    for chunk in ids.chunks(50) {
        if chunk.is_empty() {
            continue;
        }
        let joined = chunk.join(",");
        let value = api_get(auth, &format!("channels?part=statistics,snippet&id={joined}"))?;
        let Some(items) = value.get("items").and_then(Value::as_array) else {
            continue;
        };
        for item in items {
            let youtube_channel_id = string_at(item, "/id");
            if !is_valid_channel_id(&youtube_channel_id) {
                continue;
            }
            details.push(ChannelDetail {
                youtube_channel_id,
                title: string_at(item, "/snippet/title"),
                avatar_url: string_at(item, "/snippet/thumbnails/high/url"),
                subscriber_count: item
                    .pointer("/statistics/subscriberCount")
                    .and_then(Value::as_str)
                    .and_then(|raw| raw.parse().ok())
                    .unwrap_or_default(),
            });
        }
    }
    Ok(details)
}

pub fn search_videos(
    auth: &YouTubeAuth,
    query: &str,
    max_results: usize,
) -> RadarResult<Vec<SearchVideoRef>> {
    search_videos_with_options(auth, query, max_results, None, None)
}

pub fn search_videos_with_options(
    auth: &YouTubeAuth,
    query: &str,
    max_results: usize,
    relevance_language: Option<&str>,
    published_after_rfc3339: Option<&str>,
) -> RadarResult<Vec<SearchVideoRef>> {
    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
    serializer
        .append_pair("part", "snippet")
        .append_pair("type", "video")
        .append_pair("videoDuration", "medium")
        .append_pair("order", "viewCount")
        .append_pair("maxResults", &max_results.clamp(1, 50).to_string())
        .append_pair("q", query);
    if let Some(lang) = relevance_language.map(str::trim).filter(|v| !v.is_empty()) {
        serializer.append_pair("relevanceLanguage", lang);
    }
    if let Some(after) = published_after_rfc3339
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        serializer.append_pair("publishedAfter", after);
    }
    let encoded = serializer.finish();
    let value = api_get(auth, &format!("search?{encoded}"))?;
    let mut videos = Vec::new();
    if let Some(items) = value.get("items").and_then(Value::as_array) {
        for item in items {
            let youtube_video_id = string_at(item, "/id/videoId");
            let youtube_channel_id = string_at(item, "/snippet/channelId");
            if is_valid_video_id(&youtube_video_id) && is_valid_channel_id(&youtube_channel_id) {
                videos.push(SearchVideoRef {
                    youtube_video_id,
                    youtube_channel_id,
                });
            }
        }
    }
    Ok(videos)
}
