//! Flux binaire de la page vers FFmpeg : paquets `TCF1`, images brutes, paliers répétés.
//!
//! Un sous-titre fixe n'est peint et transmis qu'une fois ; il est ensuite répété ici, en mémoire.
//! Aucun PNG ni base64 avec le composant CEF. Le repli Edge envoie du PNG, décodé à l'arrivée.
use super::process::CANCELLED;
use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::time::{Duration, Instant};

pub const SINK_CLOSED: &str = "FFmpeg n’accepte plus d’images";
const MAX_PAYLOAD_BYTES: usize = 3840 * 3840 * 4;
/// Une animation codée a 30 s pour répondre ; au-delà de ce délai, la page est bloquée.
const PACKET_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, PartialEq)]
pub enum Packet {
    /// BGRA prémultiplié, tel que peint par `OnPaint`.
    Bgra { start: u32, duration: u32, pixels: Vec<u8> },
    /// PNG non prémultiplié, du repli Edge.
    Png { start: u32, duration: u32, bytes: Vec<u8> },
    End,
    Error(String),
}

fn read_packet(source: &mut impl Read) -> std::io::Result<Packet> {
    let mut header = [0u8; 17];
    source.read_exact(&mut header)?;
    let word = |at: usize| u32::from_le_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]]);
    let invalid = |text: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, text.to_owned());
    let length = word(13) as usize;
    if &header[..4] != b"TCF1" || length > MAX_PAYLOAD_BYTES {
        return Err(invalid("Le moteur de scène a envoyé un flux illisible."));
    }
    let mut payload = vec![0u8; length];
    source.read_exact(&mut payload)?;
    let (start, duration) = (word(5), word(9));
    match header[4] {
        0 => Ok(Packet::Bgra { start, duration, pixels: payload }),
        1 => Ok(Packet::Png { start, duration, bytes: payload }),
        2 => Ok(Packet::End),
        3 => Ok(Packet::Error(String::from_utf8_lossy(&payload).into_owned())),
        _ => Err(invalid("Le moteur de scène a envoyé un paquet inconnu.")),
    }
}

/// Lit les paquets dans un fil dédié : l'attente reste annulable et bornée dans le temps.
pub struct PacketStream(Receiver<Packet>);

impl PacketStream {
    pub fn start(mut source: impl Read + Send + 'static) -> Self {
        let (sender, receiver): (SyncSender<Packet>, _) = sync_channel(2);
        std::thread::spawn(move || {
            loop {
                // Une erreur annoncée par la page ne ferme pas le flux ; une erreur de lecture, si.
                let (packet, closed) = match read_packet(&mut source) {
                    Ok(packet) => (packet, false),
                    Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => {
                        let text = "Le moteur de scène s’est arrêté pendant l’export.";
                        (Packet::Error(text.into()), true)
                    }
                    Err(error) => (Packet::Error(error.to_string()), true),
                };
                if sender.send(packet).is_err() || closed {
                    break;
                }
            }
        });
        Self(receiver)
    }

    pub fn next(&self, stopped: &dyn Fn() -> bool) -> Result<Packet, String> {
        let deadline = Instant::now() + PACKET_TIMEOUT;
        loop {
            if stopped() {
                return Err(CANCELLED.into());
            }
            match self.0.recv_timeout(Duration::from_millis(100)) {
                Ok(packet) => return Ok(packet),
                Err(RecvTimeoutError::Timeout) if Instant::now() < deadline => {}
                Err(RecvTimeoutError::Timeout) => {
                    return Err("Le moteur de scène ne répond plus depuis deux minutes.".into());
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("Le moteur de scène s’est arrêté pendant l’export.".into());
                }
            }
        }
    }
}

/// Format attendu par l'entrée `rawvideo` de FFmpeg.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameLayout {
    /// Image composite opaque : les octets du navigateur, sans conversion.
    Opaque,
    /// Calque : YUVA 4:2:0 BT.709 non prémultiplié, le format d'`overlay`. Converti une fois par
    /// palier, là où FFmpeg le referait à chaque image répétée.
    Overlay,
}

impl FrameLayout {
    pub fn pixel_format(self) -> &'static str {
        match self {
            Self::Opaque => "bgra",
            Self::Overlay => "yuva420p",
        }
    }
}

/// Image décodée, quatre octets par pixel.
struct Picture {
    pixels: Vec<u8>,
    /// Rouge en premier (PNG) plutôt que bleu (BGRA).
    red_first: bool,
    premultiplied: bool,
}

fn decode(packet: Packet, width: u32, height: u32) -> Result<(u32, u32, Picture), String> {
    let (start, duration, picture) = match packet {
        Packet::Bgra { start, duration, pixels } => {
            (start, duration, Picture { pixels, red_first: false, premultiplied: true })
        }
        Packet::Png { start, duration, bytes } => {
            let decoded = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
                .map_err(|error| format!("Image de scène illisible : {error}"))?
                .into_rgba8();
            if decoded.dimensions() != (width, height) {
                return Err("La scène a été peinte à une taille inattendue.".into());
            }
            let picture = Picture { pixels: decoded.into_raw(), red_first: true, premultiplied: false };
            (start, duration, picture)
        }
        Packet::Error(message) => return Err(message),
        Packet::End => return Err("Fin de segment inattendue.".into()),
    };
    if picture.pixels.len() != width as usize * height as usize * 4 {
        return Err("La scène a été peinte à une taille inattendue.".into());
    }
    Ok((start, duration, picture))
}

fn to_opaque(mut picture: Picture) -> Vec<u8> {
    if picture.red_first {
        for pixel in picture.pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
    }
    picture.pixels
}

/// BT.709 plage limitée, en virgule fixe 16 bits, sur des composantes non prémultipliées.
fn luma(r: i32, g: i32, b: i32) -> u8 {
    ((11_966 * r + 40_254 * g + 4_064 * b + (16 << 16) + 32_768) >> 16) as u8
}

fn chroma(r: i32, g: i32, b: i32) -> (u8, u8) {
    let blue = (-6_596 * r - 22_189 * g + 28_785 * b + (128 << 16) + 32_768) >> 16;
    let red = (28_785 * r - 26_145 * g - 2_640 * b + (128 << 16) + 32_768) >> 16;
    (blue as u8, red as u8)
}

/// Convertit un calque en plans Y, U, V puis A. La couleur d'un bloc 2 × 2 est pondérée par
/// l'opacité : un pixel transparent ne ternit pas le bord d'une lettre.
fn to_overlay(picture: &Picture, width: u32, height: u32) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    let (half_w, half_h) = (w.div_ceil(2), h.div_ceil(2));
    let mut out = vec![0u8; w * h * 2 + half_w * half_h * 2];
    let (y_plane, rest) = out.split_at_mut(w * h);
    let (u_plane, rest) = rest.split_at_mut(half_w * half_h);
    let (v_plane, a_plane) = rest.split_at_mut(half_w * half_h);
    let (red, blue) = if picture.red_first { (0, 2) } else { (2, 0) };
    // Sommes prémultipliées par bloc : rouge, vert, bleu, opacité.
    let mut blocks = vec![[0u32; 4]; half_w];
    for y in 0..h {
        if y % 2 == 0 {
            blocks.fill([0; 4]);
        }
        let row = &picture.pixels[y * w * 4..(y + 1) * w * 4];
        for (x, pixel) in row.chunks_exact(4).enumerate() {
            let alpha = u32::from(pixel[3]);
            a_plane[y * w + x] = pixel[3];
            if alpha == 0 {
                y_plane[y * w + x] = 16;
                continue;
            }
            let straight = |value: u8| {
                let value = u32::from(value);
                if picture.premultiplied && alpha < 255 {
                    ((value * 255 + alpha / 2) / alpha).min(255)
                } else {
                    value
                }
            };
            let (r, g, b) = (straight(pixel[red]), straight(pixel[1]), straight(pixel[blue]));
            y_plane[y * w + x] = luma(r as i32, g as i32, b as i32);
            let block = &mut blocks[x / 2];
            for (sum, value) in block.iter_mut().zip([r * alpha, g * alpha, b * alpha, alpha]) {
                *sum += value;
            }
        }
        if y % 2 == 1 || y + 1 == h {
            let at = y / 2 * half_w;
            for (x, [r, g, b, alpha]) in blocks.iter().copied().enumerate() {
                let mean = |sum: u32| (sum + alpha / 2).checked_div(alpha).unwrap_or(0) as i32;
                (u_plane[at + x], v_plane[at + x]) = chroma(mean(r), mean(g), mean(b));
            }
        }
    }
    out
}

/// Ce que la page doit livrer pour un segment.
#[derive(Clone, Copy)]
pub struct FrameSpec {
    pub size: (u32, u32),
    pub frames: u32,
    pub layout: FrameLayout,
}

/// Recopie les paliers d'un segment vers FFmpeg jusqu'à la fin annoncée par la page.
/// Rend le nombre d'images distinctes réellement peintes.
pub fn pump_frames(
    packets: &PacketStream,
    sink: &mut impl Write,
    spec: FrameSpec,
    stopped: &dyn Fn() -> bool,
    advanced: &dyn Fn(u32),
) -> Result<u32, String> {
    let FrameSpec { size: (width, height), frames, layout } = spec;
    let mut written = 0;
    let mut painted = 0;
    loop {
        let packet = packets.next(stopped)?;
        if packet == Packet::End {
            break;
        }
        let (start, duration, picture) = decode(packet, width, height)?;
        if start != written || duration == 0 || duration > frames - written {
            return Err("Les images de la scène sont arrivées dans le désordre.".into());
        }
        let bytes = match layout {
            FrameLayout::Opaque => to_opaque(picture),
            FrameLayout::Overlay => to_overlay(&picture, width, height),
        };
        for _ in 0..duration {
            if stopped() {
                return Err(CANCELLED.into());
            }
            sink.write_all(&bytes)
                .map_err(|error| format!("{SINK_CLOSED} : {error}"))?;
        }
        written += duration;
        painted += 1;
        advanced(duration);
    }
    if written != frames {
        return Err(format!("La scène a produit {written} images sur {frames}."));
    }
    Ok(painted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn packet(kind: u8, start: u32, duration: u32, payload: &[u8]) -> Vec<u8> {
        let mut bytes = b"TCF1".to_vec();
        bytes.push(kind);
        for word in [start, duration, payload.len() as u32] {
            bytes.extend(word.to_le_bytes());
        }
        bytes.extend(payload);
        bytes
    }

    fn pump(bytes: Vec<u8>, frames: u32, layout: FrameLayout) -> (Result<u32, String>, Vec<u8>) {
        let packets = PacketStream::start(Cursor::new(bytes));
        let mut sink = Vec::new();
        let spec = FrameSpec { size: (2, 2), frames, layout };
        let result = pump_frames(&packets, &mut sink, spec, &|| false, &|_| {});
        (result, sink)
    }

    #[test]
    fn a_static_run_is_painted_once_and_repeated() {
        let mut bytes = packet(0, 0, 3, &[10; 16]);
        bytes.extend(packet(0, 3, 1, &[20; 16]));
        bytes.extend(packet(2, 0, 0, &[]));
        let (painted, sink) = pump(bytes, 4, FrameLayout::Opaque);
        assert_eq!(painted, Ok(2));
        assert_eq!(sink.len(), 4 * 16);
        assert_eq!((sink[2 * 16], sink[3 * 16]), (10, 20));
    }

    #[test]
    fn missing_frames_engine_errors_and_garbage_are_refused() {
        let mut short = packet(0, 0, 1, &[0; 16]);
        short.extend(packet(2, 0, 0, &[]));
        assert!(pump(short, 2, FrameLayout::Opaque).0.unwrap_err().contains("1 images sur 2"));
        let explained = pump(packet(3, 0, 0, "Image illisible".as_bytes()), 1, FrameLayout::Opaque);
        assert_eq!(explained.0, Err("Image illisible".into()));
        assert!(pump(vec![7; 40], 1, FrameLayout::Opaque).0.is_err());
        assert!(pump(packet(0, 0, 1, &[0; 8]), 1, FrameLayout::Opaque).0.is_err());
    }

    #[test]
    fn overlay_colors_match_bt709_and_edges_stay_clean() {
        // Rouge pur à demi transparent, prémultiplié, à côté de pixels vides.
        let mut pixels = vec![0u8; 16];
        pixels[..4].copy_from_slice(&[0, 0, 128, 128]);
        let picture = Picture { pixels, red_first: false, premultiplied: true };
        let out = to_overlay(&picture, 2, 2);
        assert_eq!(out.len(), 4 + 1 + 1 + 4);
        assert_eq!(out[..4], [63, 16, 16, 16]);
        assert_eq!(out[4..6], [102, 240]);
        assert_eq!(out[6..], [128, 0, 0, 0]);
        assert_eq!((luma(255, 255, 255), chroma(255, 255, 255)), (235, (128, 128)));
        assert_eq!((luma(0, 0, 0), chroma(0, 0, 0)), (16, (128, 128)));
    }

    #[test]
    fn a_stopped_export_never_waits_for_the_page() {
        struct Silent;
        impl Read for Silent {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                std::thread::sleep(Duration::from_secs(3));
                Ok(0)
            }
        }
        let packets = PacketStream::start(Silent);
        assert_eq!(packets.next(&|| true), Err(CANCELLED.to_owned()));
    }
}
