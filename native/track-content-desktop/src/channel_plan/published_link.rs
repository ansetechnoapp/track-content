//! Lien entre un sujet du plan et sa vidéo publiée sur la plateforme de la chaîne.

use super::{ChannelPlanItemRecord, PlanError, PlanResult, database_error};
use crate::channel_analytics::AnalyticsPlatform;
use crate::creators_radar::{tiktok_oembed, youtube};
use rusqlite::{Connection, OptionalExtension, params};

/// Une heure locale en avance sur l’heure universelle ne rend pas une date fausse.
const CLOCK_TOLERANCE_MS: i64 = 24 * 60 * 60 * 1_000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct PublishedLink {
    pub external_id: Option<String>,
    pub url: Option<String>,
    pub at_ms: Option<i64>,
}

impl PublishedLink {
    fn stored(item: Option<&ChannelPlanItemRecord>) -> Self {
        item.map(|item| Self {
            external_id: item.published_external_id.clone(),
            url: item.published_url.clone(),
            at_ms: item.published_at_ms,
        })
        .unwrap_or_default()
    }

    /// Un champ absent garde le lien enregistré, un champ vide le retire en entier.
    /// La date n’est jamais supposée : la plateforme la donne à la synchronisation.
    pub fn resolve(
        requested: &Self,
        item: Option<&ChannelPlanItemRecord>,
        platform: AnalyticsPlatform,
        now_ms: i64,
    ) -> PlanResult<Self> {
        let stored = Self::stored(item);
        let url = requested.url.as_deref().map(str::trim);
        let id = requested.external_id.as_deref().map(str::trim);
        let given = |value: Option<&str>| value.is_some_and(|value| !value.is_empty());
        let mut link = if given(url) || given(id) {
            let by_url = url.filter(|url| !url.is_empty()).map(|url| from_url(url, platform));
            let by_id = id.filter(|id| !id.is_empty()).map(|id| from_id(id, platform));
            let (by_url, by_id) = (by_url.transpose()?, by_id.transpose()?);
            if let (Some(by_url), Some(by_id)) = (&by_url, &by_id)
                && by_url.external_id != by_id.external_id
            {
                return Err(PlanError::invalid(
                    "publishedUrl et publishedExternalId désignent deux vidéos différentes.",
                ));
            }
            let mut link = by_url.or(by_id).unwrap_or_default();
            if link.external_id == stored.external_id {
                link.url = link.url.or(stored.url);
                link.at_ms = stored.at_ms;
            }
            link
        } else if url.is_some() || id.is_some() {
            Self::default()
        } else {
            stored
        };
        if let Some(at_ms) = requested.at_ms {
            if at_ms != 0 && link.external_id.is_none() {
                return Err(PlanError::invalid(
                    "publishedAtMs demande d’abord le lien de la vidéo publiée.",
                ));
            }
            if at_ms < 0 || at_ms > now_ms.saturating_add(CLOCK_TOLERANCE_MS) {
                return Err(PlanError::invalid(
                    "publishedAtMs doit être une date passée, en millisecondes.",
                ));
            }
            link.at_ms = (at_ms != 0).then_some(at_ms);
        }
        Ok(link)
    }

    /// Deux sujets liés à la même vidéo la compteraient deux fois dans les mesures.
    pub fn ensure_unique(
        &self,
        connection: &Connection,
        account_id: &str,
        channel_id: &str,
        item_id: Option<&str>,
    ) -> PlanResult<()> {
        let Some(external_id) = self.external_id.as_deref() else {
            return Ok(());
        };
        let other: Option<String> = connection
            .query_row(
                "SELECT title FROM channel_plan_items
                 WHERE account_id=?1 AND channel_id=?2 AND published_external_id=?3
                   AND item_id<>?4 LIMIT 1",
                params![account_id, channel_id, external_id, item_id.unwrap_or_default()],
                |row| row.get(0),
            )
            .optional()
            .map_err(database_error)?;
        match other {
            Some(title) => Err(PlanError::new(
                "published_video_already_linked",
                format!("Cette vidéo est déjà liée au sujet « {title} »."),
            )),
            None => Ok(()),
        }
    }
}

fn from_url(url: &str, platform: AnalyticsPlatform) -> PlanResult<PublishedLink> {
    let is_link = url.contains("://");
    let youtube_id = youtube::extract_youtube_video_id(url)
        .filter(|_| is_link)
        .map(|video| video.video_id);
    let tiktok = tiktok_oembed::parse_video_url(url).ok();
    match (platform, youtube_id, tiktok) {
        (AnalyticsPlatform::Youtube, Some(id), _) => Ok(PublishedLink {
            url: Some(format!("https://www.youtube.com/watch?v={id}")),
            external_id: Some(id),
            at_ms: None,
        }),
        (AnalyticsPlatform::Tiktok, _, Some(video)) => Ok(PublishedLink {
            url: Some(video.canonical_url),
            external_id: Some(video.video_id),
            at_ms: None,
        }),
        (AnalyticsPlatform::Youtube, None, Some(_)) => Err(PlanError::invalid(
            "Ce lien est une vidéo TikTok, alors que la chaîne publie sur YouTube.",
        )),
        (AnalyticsPlatform::Tiktok, Some(_), None) => Err(PlanError::invalid(
            "Ce lien est une vidéo YouTube, alors que la chaîne publie sur TikTok.",
        )),
        (AnalyticsPlatform::Youtube, None, None) => Err(PlanError::invalid(
            "publishedUrl doit être le lien d’une vidéo YouTube.",
        )),
        (AnalyticsPlatform::Tiktok, None, None) => Err(PlanError::invalid(
            "publishedUrl doit être le lien complet d’une vidéo TikTok : https://www.tiktok.com/@compte/video/….",
        )),
    }
}

/// Un identifiant TikTok ne donne pas le nom du compte, donc pas d’adresse à inventer.
fn from_id(id: &str, platform: AnalyticsPlatform) -> PlanResult<PublishedLink> {
    match platform {
        AnalyticsPlatform::Youtube => youtube::extract_youtube_video_id(id)
            .filter(|video| video.video_id == id)
            .map(|video| PublishedLink {
                url: Some(format!("https://www.youtube.com/watch?v={}", video.video_id)),
                external_id: Some(video.video_id),
                at_ms: None,
            })
            .ok_or_else(|| {
                PlanError::invalid("publishedExternalId doit être l’identifiant d’une vidéo YouTube.")
            }),
        AnalyticsPlatform::Tiktok if tiktok_oembed::is_video_id(id) => Ok(PublishedLink {
            external_id: Some(id.to_owned()),
            url: None,
            at_ms: None,
        }),
        AnalyticsPlatform::Tiktok => Err(PlanError::invalid(
            "publishedExternalId doit être l’identifiant numérique d’une vidéo TikTok.",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_767_000_000_000;
    const TIKTOK: &str = "https://www.tiktok.com/@benchlab/video/7345678901234567890";

    fn link(url: Option<&str>, id: Option<&str>, at_ms: Option<i64>) -> PublishedLink {
        PublishedLink {
            external_id: id.map(str::to_owned),
            url: url.map(str::to_owned),
            at_ms,
        }
    }

    fn resolve(requested: PublishedLink, platform: AnalyticsPlatform) -> PlanResult<PublishedLink> {
        PublishedLink::resolve(&requested, None, platform, NOW)
    }

    #[test]
    fn a_pasted_link_never_invents_a_publication_date() {
        let youtube = resolve(
            link(Some(" https://youtu.be/dQw4w9WgXcQ?t=3 "), None, None),
            AnalyticsPlatform::Youtube,
        )
        .unwrap();
        assert_eq!(
            youtube,
            link(Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ"), Some("dQw4w9WgXcQ"), None)
        );
        let tiktok = resolve(link(Some(TIKTOK), None, None), AnalyticsPlatform::Tiktok).unwrap();
        assert_eq!(tiktok, link(Some(TIKTOK), Some("7345678901234567890"), None));
    }

    #[test]
    fn the_link_must_match_the_platform_of_the_channel() {
        let wrong = [
            (AnalyticsPlatform::Youtube, TIKTOK, "TikTok"),
            (AnalyticsPlatform::Tiktok, "https://youtu.be/dQw4w9WgXcQ", "YouTube"),
        ];
        for (platform, url, named) in wrong {
            let error = resolve(link(Some(url), None, None), platform).unwrap_err();
            assert!(error.message.contains(named), "{}", error.message);
        }
        for (platform, id) in [
            (AnalyticsPlatform::Youtube, "7345678901234567890"),
            (AnalyticsPlatform::Tiktok, "dQw4w9WgXcQ"),
            (AnalyticsPlatform::Youtube, "https://youtu.be/dQw4w9WgXcQ"),
        ] {
            assert!(resolve(link(None, Some(id), None), platform).is_err(), "{id}");
        }
    }

    #[test]
    fn contradictory_links_and_impossible_dates_are_refused() {
        let youtube = AnalyticsPlatform::Youtube;
        let url = Some("https://youtu.be/dQw4w9WgXcQ");
        assert!(resolve(link(url, Some("aaaaaaaaaaa"), None), youtube).is_err());
        assert!(resolve(link(url, None, Some(-1)), youtube).is_err());
        assert!(resolve(link(url, None, Some(NOW + 3 * CLOCK_TOLERANCE_MS)), youtube).is_err());
        assert!(resolve(link(None, None, Some(NOW - 1)), youtube).is_err());
        let dated = resolve(link(url, Some("dQw4w9WgXcQ"), Some(NOW - 1)), youtube).unwrap();
        assert_eq!(dated.at_ms, Some(NOW - 1));
    }
}
