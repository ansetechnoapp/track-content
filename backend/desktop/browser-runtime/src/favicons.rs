//! Validation et fraîcheur des favicons (protocole v11, Lot B3).
//!
//! - CEF télécharge l’icône sans cookie (`is_favicon = 1`); seul un PNG décodé
//!   puis réencodé par Chromium, borné en taille, traverse l’IPC.
//! - Chaque page porte une génération liée à son origine : une réponse arrivée
//!   après une navigation vers un autre site est ignorée.

use std::collections::HashMap;

/// Taille demandée à CEF, en DIP. Il livre jusqu’à deux pixels par DIP, soit au
/// plus `MAX_DIMENSION`; demander 32 renverrait un PNG de 64 px, donc refusé.
pub(crate) const REQUESTED_DIP: u32 = 16;
const MAX_DIMENSION: u32 = 32;
/// Un PNG 32×32 RGBA non compressible pèse environ 4 208 octets, en-têtes compris.
/// Une fois en base64 (5 800 octets), l’événement reste loin de `MAX_MESSAGE`.
const MAX_PNG_BYTES: usize = 4_350;
const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Favicon {
    pub key: String,
    pub png_base64: String,
}

#[derive(Default)]
struct PageEpoch {
    origin: String,
    generation: u64,
    key: Option<String>,
}

#[derive(Default)]
pub(crate) struct FaviconEpochs {
    pages: HashMap<i32, PageEpoch>,
}

impl FaviconEpochs {
    /// Signale l’adresse courante; renvoie `true` si une icône affichée devient périmée.
    pub(crate) fn navigated(&mut self, page_id: i32, page_url: &str) -> bool {
        let origin = origin(page_url);
        let page = self.pages.entry(page_id).or_default();
        if page.origin == origin {
            return false;
        }
        page.origin = origin;
        page.generation += 1;
        page.key.take().is_some()
    }

    pub(crate) fn closed(&mut self, page_id: i32) {
        self.pages.remove(&page_id);
    }

    /// Génération à joindre au téléchargement; `None` pour une page inconnue.
    pub(crate) fn generation(&self, page_id: i32) -> Option<u64> {
        self.pages.get(&page_id).map(|page| page.generation)
    }

    /// Renvoie l’icône à publier, ou `None` si elle est périmée ou déjà affichée.
    pub(crate) fn accept(
        &mut self,
        page_id: i32,
        generation: u64,
        png: &[u8],
    ) -> Result<Option<Favicon>, &'static str> {
        let Some(page) = self
            .pages
            .get_mut(&page_id)
            .filter(|page| page.generation == generation)
        else {
            return Ok(None);
        };
        let favicon = validate(png)?;
        if page.key.as_ref() == Some(&favicon.key) {
            return Ok(None);
        }
        page.key = Some(favicon.key.clone());
        Ok(Some(favicon))
    }
}

fn validate(png: &[u8]) -> Result<Favicon, &'static str> {
    if png.len() < 24 || png[..8] != PNG_MAGIC || &png[12..16] != b"IHDR" {
        return Err("PNG invalide");
    }
    if png.len() > MAX_PNG_BYTES {
        return Err("PNG trop lourd");
    }
    let dimension = |at: usize| u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]);
    if ![dimension(16), dimension(20)]
        .iter()
        .all(|side| (1..=MAX_DIMENSION).contains(side))
    {
        return Err("dimensions hors borne");
    }
    Ok(Favicon {
        key: content_key(png),
        png_base64: base64(png),
    })
}

fn origin(url: &str) -> String {
    url::Url::parse(url).map_or_else(
        |_| url.to_owned(),
        |parsed| match parsed.origin() {
            url::Origin::Opaque(_) => parsed[..url::Position::BeforePath].to_owned(),
            origin => origin.ascii_serialization(),
        },
    )
}

/// Clé FNV-1a du contenu : deux sites à l’icône identique partagent l’image.
fn content_key(png: &[u8]) -> String {
    let hash = png.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    format!("fav_{hash:016x}")
}

/// RFC 4648; le manifeste protégé du runtime n’expose pas de crate base64.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let group = chunk
            .iter()
            .chain([&0, &0])
            .take(3)
            .fold(0_u32, |group, byte| (group << 8) | u32::from(*byte));
        for position in 0..4 {
            encoded.push(if position <= chunk.len() {
                char::from(ALPHABET[(group >> (18 - 6 * position)) as usize & 63])
            } else {
                '='
            });
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{Event, MAX_MESSAGE};

    fn png(side: u32, len: usize) -> Vec<u8> {
        let mut out = PNG_MAGIC.to_vec();
        out.extend(13_u32.to_be_bytes());
        out.extend(b"IHDR");
        out.extend(side.to_be_bytes());
        out.extend(side.to_be_bytes());
        out.resize(len, 0x2A);
        out
    }

    #[test]
    fn base64_matches_rfc_4648_vectors() {
        for (input, expected) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(input.as_bytes()), expected);
        }
        assert_eq!(base64(&[0xFB, 0xFF, 0xFE]), "+//+");
    }

    #[test]
    fn rejects_invalid_or_oversized_images() {
        for refused in [
            b"not-a-png".to_vec(),
            png(0, 64),
            png(64, 64),
            png(32, MAX_PNG_BYTES + 1),
        ] {
            assert!(validate(&refused).is_err());
        }
    }

    #[test]
    fn the_heaviest_accepted_icon_fits_in_one_ipc_message() {
        let favicon = validate(&png(MAX_DIMENSION, MAX_PNG_BYTES)).unwrap();
        let event = Event::FaviconUpdated {
            page_id: i32::MAX,
            favicon_key: Some(favicon.key),
            png_base64: Some(favicon.png_base64),
        };
        assert!(serde_json::to_vec(&event).unwrap().len() < MAX_MESSAGE);
    }

    #[test]
    fn stale_download_is_ignored_after_a_cross_origin_navigation() {
        let mut epochs = FaviconEpochs::default();
        assert!(!epochs.navigated(7, "https://google.com/search?q=1"));
        let stale = epochs.generation(7).unwrap();
        let first = epochs.accept(7, stale, &png(16, 64)).unwrap();
        assert!(first.is_some());
        assert!(!epochs.navigated(7, "https://google.com/maps"), "même origine : icône gardée");
        assert_eq!(epochs.accept(7, stale, &png(16, 64)), Ok(None), "icône déjà affichée");

        assert!(epochs.navigated(7, "https://commons.wikimedia.org/"), "l’ancienne icône est retirée");
        assert_eq!(epochs.accept(7, stale, &png(16, 72)), Ok(None));
        let fresh = epochs.generation(7).unwrap();
        assert!(epochs.accept(7, fresh, &png(16, 72)).unwrap().is_some());

        epochs.closed(7);
        assert_eq!(epochs.generation(7), None);
        assert_eq!(epochs.accept(7, fresh, &png(16, 72)), Ok(None));
    }

    #[test]
    fn blank_and_internal_pages_have_their_own_origin() {
        assert_ne!(origin("about:blank"), origin("chrome://bookmarks/"));
        assert_ne!(origin("chrome://extensions/"), origin("chrome://bookmarks/"));
        assert_eq!(origin("https://a.test:443/x"), origin("https://a.test/y"));
    }
}
