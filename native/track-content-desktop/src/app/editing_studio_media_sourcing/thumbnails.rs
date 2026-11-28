//! Chargement asynchrone et borné des vignettes d'aperçu pour le sourcing média
//! (Pixabay / Pexels) dans l'onglet MÉDIAS du Studio.

use std::collections::{HashMap, VecDeque};
use std::io::{Cursor, Read};
use std::net::{IpAddr, ToSocketAddrs};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use super::egui;
use url::Url;

const MAX_CONCURRENT_WORKERS: usize = 4;
const MAX_THUMBNAIL_BYTES: u64 = 4 * 1024 * 1024;
const MAX_REDIRECTS: usize = 3;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const THUMB_DECODE_MAX_WIDTH: u32 = 240;
const THUMB_DECODE_MAX_HEIGHT: u32 = 135;

pub(super) enum ThumbnailState {
    Loading,
    Ready(egui::TextureHandle),
    Failed(String),
}

struct ThumbnailPixels {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

struct ThumbnailTask {
    url: String,
    generation: u64,
}

struct ThumbnailReply {
    url: String,
    generation: u64,
    result: Result<ThumbnailPixels, String>,
}

struct ThumbnailJob {
    url: String,
    generation: u64,
    receiver: mpsc::Receiver<ThumbnailReply>,
}

#[derive(Default)]
pub(super) struct ThumbnailLoader {
    generation: u64,
    entries: HashMap<String, ThumbnailState>,
    queue: VecDeque<ThumbnailTask>,
    active_jobs: Vec<ThumbnailJob>,
}

impl ThumbnailLoader {
    pub(super) fn reset(&mut self) {
        self.generation = self.generation.saturating_add(1);
        self.entries.clear();
        self.queue.clear();
        self.active_jobs.clear();
    }

    pub(super) fn texture_for(&self, url: &str) -> Option<&egui::TextureHandle> {
        match self.entries.get(url) {
            Some(ThumbnailState::Ready(texture)) => Some(texture),
            _ => None,
        }
    }

    pub(super) fn status_for(&self, url: &str) -> Option<&ThumbnailState> {
        self.entries.get(url)
    }

    pub(super) fn ensure_requested(&mut self, url: &str) {
        if self.entries.contains_key(url) {
            return;
        }
        if let Err(error) = validate_thumbnail_url(url) {
            self.entries
                .insert(url.to_owned(), ThumbnailState::Failed(error));
            return;
        }
        self.entries.insert(url.to_owned(), ThumbnailState::Loading);
        self.queue.push_back(ThumbnailTask {
            url: url.to_owned(),
            generation: self.generation,
        });
    }

    pub(super) fn poll(&mut self, ctx: &egui::Context) {
        let mut remaining = Vec::with_capacity(self.active_jobs.len());
        for job in self.active_jobs.drain(..) {
            match job.receiver.try_recv() {
                Ok(reply) if reply.generation == self.generation && job.generation == self.generation => {
                    match reply.result {
                        Ok(pixels) => {
                            let image = egui::ColorImage::from_rgba_unmultiplied(
                                [pixels.width, pixels.height],
                                &pixels.rgba,
                            );
                            let texture = ctx.load_texture(
                                format!("media-sourcing-thumb-{}", reply.url),
                                image,
                                egui::TextureOptions::LINEAR,
                            );
                            self.entries
                                .insert(reply.url, ThumbnailState::Ready(texture));
                        }
                        Err(error) => {
                            self.entries
                                .insert(reply.url, ThumbnailState::Failed(error));
                        }
                    }
                    ctx.request_repaint();
                }
                Ok(_) => {}
                Err(mpsc::TryRecvError::Empty) => remaining.push(job),
                Err(mpsc::TryRecvError::Disconnected) => {
                    if job.generation == self.generation {
                        self.entries.insert(
                            job.url,
                            ThumbnailState::Failed("Chargement de la vignette interrompu.".into()),
                        );
                    }
                }
            }
        }
        self.active_jobs = remaining;

        while self.active_jobs.len() < MAX_CONCURRENT_WORKERS {
            let Some(task) = self.queue.pop_front() else {
                break;
            };
            if task.generation != self.generation {
                continue;
            }
            let (tx, receiver) = mpsc::channel();
            let worker_url = task.url.clone();
            let worker_generation = task.generation;
            let spawn = thread::Builder::new()
                .name("studio-media-sourcing-thumb".into())
                .spawn(move || {
                    let result = fetch_thumbnail(&worker_url);
                    let _ = tx.send(ThumbnailReply {
                        url: worker_url,
                        generation: worker_generation,
                        result,
                    });
                });
            if let Err(error) = spawn {
                self.entries.insert(
                    task.url,
                    ThumbnailState::Failed(format!("Worker vignette indisponible : {error}")),
                );
                continue;
            }
            self.active_jobs.push(ThumbnailJob {
                url: task.url,
                generation: task.generation,
                receiver,
            });
        }

        if !self.active_jobs.is_empty() || !self.queue.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }
}

#[cfg(test)]
pub(super) fn is_allowed_thumbnail_url(raw: &str) -> bool {
    validate_thumbnail_url(raw).is_ok()
}

fn validate_thumbnail_url(raw: &str) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|_| "URL de vignette invalide.".to_owned())?;
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    let allowed_host = matches!(
        host.as_str(),
        "images.pexels.com" | "cdn.pixabay.com" | "pixabay.com" | "i.vimeocdn.com"
    ) || host.ends_with(".pixabay.com");
    if url.scheme() != "https"
        || url.port().is_some_and(|port| port != 443)
        || !url.username().is_empty()
        || url.password().is_some()
        || !allowed_host
    {
        return Err("Hôte de vignette non autorisé.".into());
    }
    Ok(url)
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
        }
        IpAddr::V6(ip) => {
            if let Some(mapped) = ip.to_ipv4_mapped() {
                return is_public_ip(IpAddr::V4(mapped));
            }
            !ip.is_loopback() && !ip.is_unspecified() && !ip.is_multicast()
        }
    }
}

fn resolve_public_host(host: &str) -> Result<Vec<std::net::SocketAddr>, String> {
    let addresses = (host, 443)
        .to_socket_addrs()
        .map_err(|error| format!("Résolution DNS vignette impossible : {error}"))?
        .collect::<Vec<_>>();
    if addresses.is_empty() || addresses.iter().any(|address| !is_public_ip(address.ip())) {
        return Err("L'hôte de vignette ne résout pas vers une adresse publique.".into());
    }
    Ok(addresses)
}

fn fetch_thumbnail(raw_url: &str) -> Result<ThumbnailPixels, String> {
    let mut current = validate_thumbnail_url(raw_url)?;
    let deadline = Instant::now() + REQUEST_TIMEOUT;

    for redirect in 0..=MAX_REDIRECTS {
        let host = current.host_str().ok_or("URL sans hôte")?;
        let addresses = resolve_public_host(host)?;
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("Délai vignette dépassé.".into());
        }
        let client = reqwest::blocking::Client::builder()
            .no_proxy()
            .resolve_to_addrs(host, &addresses)
            .connect_timeout(Duration::from_secs(6))
            .timeout(remaining)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("TrackContentDesktop/1.0")
            .build()
            .map_err(|error| format!("Client vignette impossible : {}", error.without_url()))?;
        let response = client
            .get(current.clone())
            .send()
            .map_err(|error| format!("Requête vignette échouée : {}", error.without_url()))?;
        if response.status().is_redirection() {
            if redirect == MAX_REDIRECTS {
                return Err("Trop de redirections pour la vignette.".into());
            }
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| "Redirection vignette sans cible.".to_owned())?;
            let next = current
                .join(location)
                .map_err(|_| "Redirection vignette invalide.".to_owned())?;
            current = validate_thumbnail_url(next.as_str())?;
            continue;
        }
        if !response.status().is_success() {
            return Err(format!("Vignette HTTP {}.", response.status().as_u16()));
        }
        if response
            .content_length()
            .is_some_and(|length| length > MAX_THUMBNAIL_BYTES)
        {
            return Err("Vignette trop volumineuse.".into());
        }
        let mut bytes = Vec::new();
        response
            .take(MAX_THUMBNAIL_BYTES.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|error| format!("Lecture vignette impossible : {error}"))?;
        if bytes.is_empty() || bytes.len() as u64 > MAX_THUMBNAIL_BYTES {
            return Err("Taille de vignette hors limite.".into());
        }
        return decode_thumbnail_bytes(&bytes);
    }
    Err("Redirections vignette interrompues.".into())
}

fn decode_thumbnail_bytes(bytes: &[u8]) -> Result<ThumbnailPixels, String> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| format!("Format de vignette illisible : {error}"))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let decoded = reader
        .decode()
        .map_err(|error| format!("Décodage vignette impossible : {error}"))?;
    let thumb = decoded
        .thumbnail(THUMB_DECODE_MAX_WIDTH, THUMB_DECODE_MAX_HEIGHT)
        .to_rgba8();
    Ok(ThumbnailPixels {
        width: thumb.width() as usize,
        height: thumb.height() as usize,
        rgba: thumb.into_raw(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowed_thumbnail_hosts_reject_untrusted_origins() {
        assert!(is_allowed_thumbnail_url(
            "https://images.pexels.com/videos/48657/pexels-photo.jpeg"
        ));
        assert!(is_allowed_thumbnail_url(
            "https://cdn.pixabay.com/photo/2020/01/01/sample.jpg"
        ));
        assert!(is_allowed_thumbnail_url(
            "https://i.vimeocdn.com/video/123456_640x360.jpg"
        ));
        assert!(!is_allowed_thumbnail_url(
            "http://images.pexels.com/photo.jpg"
        ));
        assert!(!is_allowed_thumbnail_url(
            "https://evil.example.com/photo.jpg"
        ));
    }

    #[test]
    fn reset_invalidates_pending_generation() {
        let mut loader = ThumbnailLoader::default();
        let initial_gen = loader.generation;
        loader.ensure_requested("https://images.pexels.com/photos/1/a.jpg");
        assert!(matches!(
            loader.status_for("https://images.pexels.com/photos/1/a.jpg"),
            Some(ThumbnailState::Loading)
        ));
        loader.reset();
        assert_eq!(loader.generation, initial_gen + 1);
        assert!(loader.status_for("https://images.pexels.com/photos/1/a.jpg").is_none());
    }
}
