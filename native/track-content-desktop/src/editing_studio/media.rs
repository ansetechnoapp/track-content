use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{BufRead, BufReader, Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Stdio,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use super::store::{PresentRequest, StudioStore, Version};

#[derive(Clone, Copy)]
pub(super) struct ImageMediaFormat {
    pub(super) extensions: &'static [&'static str],
    pub(super) ffprobe_codecs: &'static [&'static str],
}

const IMAGE_MEDIA_FORMATS: &[ImageMediaFormat] = &[
    ImageMediaFormat {
        extensions: &["jpg", "jpeg"],
        ffprobe_codecs: &["mjpeg"],
    },
    ImageMediaFormat {
        extensions: &["png"],
        ffprobe_codecs: &["png"],
    },
    ImageMediaFormat {
        extensions: &["webp"],
        ffprobe_codecs: &["webp"],
    },
];

pub(super) fn image_media_format(extension: &str) -> Option<&'static ImageMediaFormat> {
    IMAGE_MEDIA_FORMATS.iter().find(|format| {
        format
            .extensions
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(extension))
    })
}

#[cfg(test)]
pub(super) fn supported_image_extensions() -> Vec<&'static str> {
    IMAGE_MEDIA_FORMATS
        .iter()
        .flat_map(|format| format.extensions.iter().copied())
        .chain(["svg"])
        .collect()
}

const MAX_INDEXED_FRAMES: u64 = 2_000_000;
const MAX_PROOF_BYTES: usize = 48 * 1024 * 1024;
const MAX_FFPROBE_JSON_BYTES: usize = 8 * 1024 * 1024;
const MAX_FFPROBE_INDEX_BYTES: usize = 128 * 1024 * 1024;
const FFPROBE_METADATA_TIMEOUT: Duration = Duration::from_secs(30);
const FFPROBE_FRAME_INDEX_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct MediaInfo {
    pub duration_seconds: f64,
    pub width: u32,
    pub height: u32,
    pub frame_count: u64,
    pub fps_num: u32,
    pub fps_den: u32,
    pub time_base_num: u32,
    pub time_base_den: u32,
    pub codec: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaHeaderInfo {
    pub duration_us: i64,
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub time_base_num: u32,
    pub time_base_den: u32,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct FramePoint {
    pub frame_index: u64,
    pub pts: i64,
    pub timestamp_us: i64,
}

#[derive(Clone, Debug)]
pub struct FrameIndex {
    pub points: Vec<FramePoint>,
}

impl FrameIndex {
    pub fn point(&self, index: u64) -> Option<FramePoint> {
        self.points.get(usize::try_from(index).ok()?).copied()
    }

    #[cfg(test)]
    pub fn nearest(&self, seconds: f64) -> Option<FramePoint> {
        if self.points.is_empty() || !seconds.is_finite() {
            return None;
        }
        let target = (seconds.max(0.0) * 1_000_000.0).round() as i64;
        let at = self
            .points
            .partition_point(|point| point.timestamp_us < target);
        match (
            at.checked_sub(1).and_then(|i| self.points.get(i)),
            self.points.get(at),
        ) {
            (Some(before), Some(after))
                if after.timestamp_us.saturating_sub(target)
                    < target.saturating_sub(before.timestamp_us) =>
            {
                Some(*after)
            }
            (Some(before), _) => Some(*before),
            (_, Some(after)) => Some(*after),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
struct ProbeOutput {
    streams: Vec<ProbeStream>,
    format: ProbeFormat,
}
#[derive(Deserialize)]
struct ProbeStream {
    codec_type: String,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    avg_frame_rate: Option<String>,
    r_frame_rate: Option<String>,
    time_base: Option<String>,
}
#[derive(Deserialize)]
struct ProbeFormat {
    format_name: Option<String>,
    duration: Option<String>,
}

pub fn inspect_media(path: &Path) -> Result<(MediaInfo, FrameIndex), String> {
    let not_cancelled = AtomicBool::new(false);
    inspect_media_cancellable(path, &not_cancelled)
}

/// Reads only the MP4 header (streams + format) through a supervised FFprobe
/// call: no frame index, no `-show_frames`, so the caller never pays the cost
/// of decoding the whole file.
pub fn inspect_media_header_cancellable(
    path: &Path,
    cancelled: &AtomicBool,
) -> Result<MediaHeaderInfo, String> {
    if cancelled.load(Ordering::Acquire) {
        return Err("L’inspection du média a été annulée.".into());
    }
    if !path.is_file() {
        return Err("Le fichier du rendu n’existe pas.".into());
    }
    if !path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("mp4"))
    {
        return Err("Le Studio accepte pour le moment uniquement les fichiers .mp4.".into());
    }
    let mut command = crate::system_command::background_command("ffprobe");
    command
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=format_name,duration:stream=codec_type,codec_name,width,height,avg_frame_rate,r_frame_rate,time_base",
            "-of",
            "json",
        ])
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let output = match crate::worker::run_media_command_cancellable(
        &mut command,
        MAX_FFPROBE_JSON_BYTES,
        64 * 1024,
        FFPROBE_METADATA_TIMEOUT,
        Some(cancelled),
    ) {
        Ok(output) => output,
        Err(error) => {
            if cancelled.load(Ordering::Acquire) || error.contains("annulée") {
                return Err("L’inspection du média a été annulée.".into());
            }
            return Err(format!("FFprobe n’a pas pu lire le MP4 : {error}"));
        }
    };
    if !output.status.success() {
        return Err(format!(
            "FFprobe n’a pas pu lire le MP4 : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let probe: ProbeOutput = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("Les métadonnées FFprobe sont incomplètes : {error}"))?;
    let video = probe
        .streams
        .iter()
        .find(|stream| stream.codec_type == "video")
        .ok_or("Le MP4 ne contient aucun flux vidéo.")?;
    if video.codec_name.as_deref() != Some("h264") {
        return Err("Le Studio attend une vidéo H.264 dans un conteneur MP4.".into());
    }
    let format_names = probe.format.format_name.as_deref().unwrap_or_default();
    if !format_names.split(',').any(|name| name == "mp4") {
        return Err("Le fichier n’est pas un conteneur MP4 pris en charge.".into());
    }
    if probe
        .streams
        .iter()
        .any(|stream| stream.codec_type == "audio" && stream.codec_name.as_deref() != Some("aac"))
    {
        return Err(
            "Les flux audio pris en charge sont AAC; ce rendu contient un autre codec audio."
                .into(),
        );
    }
    let width = video
        .width
        .filter(|value| *value > 0)
        .ok_or("La largeur de la vidéo est absente.")?;
    let height = video
        .height
        .filter(|value| *value > 0)
        .ok_or("La hauteur de la vidéo est absente.")?;
    let (fps_num, fps_den) = parse_ratio(video.avg_frame_rate.as_deref())
        .or_else(|| parse_ratio(video.r_frame_rate.as_deref()))
        .filter(|(num, den)| *num > 0 && *den > 0)
        .ok_or("FFprobe ne fournit pas de cadence exploitable.")?;
    let (time_base_num, time_base_den) = parse_ratio(video.time_base.as_deref())
        .filter(|(num, den)| *num > 0 && *den > 0)
        .ok_or("La base de temps du flux vidéo est absente.")?;
    let duration_seconds = probe
        .format
        .duration
        .as_deref()
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value > 0.0)
        .ok_or("La durée du MP4 est absente ou invalide.")?;
    Ok(MediaHeaderInfo {
        duration_us: (duration_seconds * 1_000_000.0)
            .round()
            .clamp(1.0, i64::MAX as f64) as i64,
        width,
        height,
        fps_num,
        fps_den,
        time_base_num,
        time_base_den,
    })
}

pub fn inspect_media_cancellable(
    path: &Path,
    cancelled: &AtomicBool,
) -> Result<(MediaInfo, FrameIndex), String> {
    let header = inspect_media_header_cancellable(path, cancelled)?;
    if cancelled.load(Ordering::Acquire) {
        return Err("L’inspection du média a été annulée.".into());
    }
    let (points, stream_duration) =
        probe_frame_pts(path, header.time_base_num, header.time_base_den, cancelled)?;
    let duration_us = header.duration_us.max(stream_duration);
    let info = MediaInfo {
        duration_seconds: duration_us as f64 / 1_000_000.0,
        width: header.width,
        height: header.height,
        frame_count: points.len() as u64,
        fps_num: header.fps_num,
        fps_den: header.fps_den,
        time_base_num: header.time_base_num,
        time_base_den: header.time_base_den,
        codec: "h264".into(),
    };
    if info.frame_count == 0 {
        return Err("Le MP4 ne contient aucune image décodable.".into());
    }
    Ok((info, FrameIndex { points }))
}

fn probe_frame_pts(
    path: &Path,
    time_base_num: u32,
    time_base_den: u32,
    cancelled: &AtomicBool,
) -> Result<(Vec<FramePoint>, i64), String> {
    // Sans image réordonnée ni écartée, un paquet est une image : dix minutes de vidéo s'indexent
    // en une seconde. Les autres fichiers sont décodés, seule façon sûre d'obtenir leur ordre.
    let packets = read_packet_index(path, cancelled)?;
    if packets_are_frames(&packets) {
        return parse_frame_pts(&packets, time_base_num, time_base_den, cancelled);
    }
    let frames = decode_frame_index(path, cancelled)?;
    parse_frame_pts(&frames, time_base_num, time_base_den, cancelled)
}

fn index_arguments(path: &Path, section: &str, entries: &str) -> Vec<String> {
    let mut args = [
        "-v",
        "error",
        "-select_streams",
        "v:0",
        section,
        "-show_entries",
        entries,
    ]
    .map(str::to_owned)
    .to_vec();
    args.extend(["-of".to_owned(), "csv=p=0".to_owned()]);
    args.push(path.to_string_lossy().into_owned());
    args
}

/// Simple lecture du conteneur : elle n'attend pas le bail des travaux lourds, pour qu'un autre
/// rendu en cours ne fasse pas échouer l'importation d'un export déjà terminé.
fn read_packet_index(path: &Path, cancelled: &AtomicBool) -> Result<Vec<u8>, String> {
    let entries = "packet=pts,flags:packet_side_data=";
    let mut command = crate::system_command::background_command("ffprobe");
    command
        .args(index_arguments(path, "-show_packets", entries))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let output = crate::worker::run_media_command_cancellable(
        &mut command,
        MAX_FFPROBE_INDEX_BYTES,
        64 * 1024,
        FFPROBE_FRAME_INDEX_TIMEOUT,
        Some(cancelled),
    )?;
    if !output.status.success() {
        return Err(format!(
            "Indexation FFprobe interrompue : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(output.stdout)
}

fn decode_frame_index(path: &Path, cancelled: &AtomicBool) -> Result<Vec<u8>, String> {
    let entries = "frame=best_effort_timestamp:frame_side_data=";
    let output = crate::worker::run_scheduled_media_command_cancellable_with_timeout(
        "ffprobe",
        &index_arguments(path, "-show_frames", entries),
        MAX_FFPROBE_INDEX_BYTES,
        FFPROBE_FRAME_INDEX_TIMEOUT,
        cancelled,
    )?;
    if output.status != 0 {
        return Err(format!(
            "Indexation FFprobe interrompue : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(output.stdout)
}

/// Vrai si chaque ligne `pts,indicateurs` suit la précédente et qu'aucun paquet n'est à écarter (`D`).
fn packets_are_frames(csv: &[u8]) -> bool {
    let mut previous = None;
    for line in String::from_utf8_lossy(csv).lines() {
        let mut fields = line.trim().split(',');
        let pts = fields.next().and_then(|value| value.parse::<i64>().ok());
        let kept = fields.next().is_some_and(|flags| !flags.contains('D'));
        if pts.is_none() || !kept || pts <= previous {
            return false;
        }
        previous = pts;
    }
    previous.is_some()
}

fn parse_frame_pts(
    csv: &[u8],
    time_base_num: u32,
    time_base_den: u32,
    cancelled: &AtomicBool,
) -> Result<(Vec<FramePoint>, i64), String> {
    let mut reader = BufReader::new(Cursor::new(csv));
    let mut points = Vec::new();
    let mut line = String::new();
    let mut elapsed_max = 0_i64;
    loop {
        if cancelled.load(Ordering::Acquire) {
            return Err("L’indexation des images a été annulée.".into());
        }
        line.clear();
        let count = reader
            .read_line(&mut line)
            .map_err(|error| format!("L’index d’images est incomplet : {error}"))?;
        if count == 0 {
            break;
        }
        if points.len() as u64 >= MAX_INDEXED_FRAMES {
            return Err(
                "Cette version dépasse la limite de deux millions d’images indexées.".into(),
            );
        }
        let pts = line.trim().split(',').next().unwrap_or_default().parse::<i64>().map_err(
            |_| "Une image n’a pas d’horodatage PTS exact; la revue image par image est refusée.",
        )?;
        let absolute_us = (i128::from(pts) * i128::from(time_base_num) * 1_000_000
            / i128::from(time_base_den))
        .clamp(i64::MIN as i128, i64::MAX as i128) as i64;
        let first = points
            .first()
            .map(|point: &FramePoint| point.pts)
            .unwrap_or(pts);
        let start_us = (i128::from(first) * i128::from(time_base_num) * 1_000_000
            / i128::from(time_base_den))
        .clamp(i64::MIN as i128, i64::MAX as i128) as i64;
        let timestamp_us = absolute_us.saturating_sub(start_us).max(0);
        elapsed_max = elapsed_max.max(timestamp_us);
        points.push(FramePoint {
            frame_index: points.len() as u64,
            pts,
            timestamp_us,
        });
    }
    Ok((points, elapsed_max))
}

fn parse_ratio(value: Option<&str>) -> Option<(u32, u32)> {
    let (num, den) = value?.split_once('/')?;
    Some((num.parse().ok()?, den.parse().ok()?))
}

pub fn extract_frame_png(path: &Path, frame_index: u64) -> Result<Vec<u8>, String> {
    let select = format!("select=eq(n\\,{frame_index})");
    let mut args = ["-hide_banner", "-loglevel", "error", "-i"]
        .map(str::to_owned)
        .to_vec();
    args.push(path.to_string_lossy().into_owned());
    args.extend(
        [
            "-map",
            "0:v:0",
            "-vf",
            select.as_str(),
            "-frames:v",
            "1",
            "-f",
            "image2pipe",
            "-vcodec",
            "png",
            "pipe:1",
        ]
        .map(str::to_owned),
    );
    let output =
        crate::worker::run_scheduled_media_command("ffmpeg", &args, MAX_PROOF_BYTES + 1024 * 1024)?;
    if output.stdout.len() > MAX_PROOF_BYTES {
        return Err("L’image figée dépasse la limite de 48 Mio.".into());
    }
    if output.status != 0 || output.stdout.is_empty() {
        return Err(format!(
            "FFmpeg n’a pas extrait l’image {frame_index} : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(output.stdout)
}

/// Extrait une frame au timestamp demandé sans indexer toute la vidéo.
pub fn extract_frame_png_at_us(path: &Path, timestamp_us: i64) -> Result<Vec<u8>, String> {
    let seconds = timestamp_us.max(0) as f64 / 1_000_000.0;
    let args = [
        "-hide_banner".to_owned(),
        "-loglevel".to_owned(),
        "error".to_owned(),
        "-ss".to_owned(),
        format!("{seconds:.6}"),
        "-i".to_owned(),
        path.to_string_lossy().into_owned(),
        "-map".to_owned(),
        "0:v:0".to_owned(),
        "-frames:v".to_owned(),
        "1".to_owned(),
        "-f".to_owned(),
        "image2pipe".to_owned(),
        "-vcodec".to_owned(),
        "png".to_owned(),
        "pipe:1".to_owned(),
    ];
    let output =
        crate::worker::run_scheduled_media_command("ffmpeg", &args, MAX_PROOF_BYTES + 1024 * 1024)?;
    if output.stdout.len() > MAX_PROOF_BYTES {
        return Err("L’image figée dépasse la limite de 48 Mio.".into());
    }
    if output.status != 0 || output.stdout.is_empty() {
        return Err(format!(
            "FFmpeg n’a pas extrait l’image à {seconds:.3}s : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(output.stdout)
}

/// Extracts one representative frame from a short source window instead of a single
/// counted frame. `thumbnail` keeps the sharpest candidate of the window, which a
/// fixed frame index cannot guarantee on a moving shot.
pub fn extract_sharp_frame_png(
    path: &Path,
    start_us: i64,
    end_us: i64,
    fps_num: u32,
    fps_den: u32,
    cancel: &AtomicBool,
) -> Result<Vec<u8>, String> {
    if end_us <= start_us || start_us < 0 {
        return Err("La fenêtre d’image clé est invalide.".into());
    }
    let fps = if fps_den == 0 || fps_num == 0 {
        30.0
    } else {
        f64::from(fps_num) / f64::from(fps_den)
    };
    let window_seconds = (end_us - start_us) as f64 / 1_000_000.0;
    let batch = (window_seconds * fps).round() as usize;
    let batch = batch.clamp(4, 60);
    let args = [
        "-hide_banner".to_owned(),
        "-loglevel".to_owned(),
        "error".to_owned(),
        "-ss".to_owned(),
        format!("{:.6}", start_us as f64 / 1_000_000.0),
        "-t".to_owned(),
        format!("{window_seconds:.6}"),
        "-i".to_owned(),
        path.to_string_lossy().into_owned(),
        "-vf".to_owned(),
        format!("thumbnail={batch}"),
        "-frames:v".to_owned(),
        "1".to_owned(),
        "-f".to_owned(),
        "image2pipe".to_owned(),
        "-vcodec".to_owned(),
        "png".to_owned(),
        "pipe:1".to_owned(),
    ];
    let output = crate::worker::run_scheduled_media_command_cancellable(
        "ffmpeg",
        &args,
        MAX_PROOF_BYTES + 1024 * 1024,
        cancel,
    )?;
    if output.stdout.len() > MAX_PROOF_BYTES {
        return Err("L’image figée dépasse la limite de 48 Mio.".into());
    }
    if output.status != 0 || output.stdout.is_empty() {
        return Err(format!(
            "FFmpeg n’a pas extrait d’image nette dans la fenêtre demandée : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(output.stdout)
}

pub fn present_media(
    store: &mut StudioStore,
    request: &PresentRequest,
    origin: &str,
) -> Result<Version, String> {
    let not_cancelled = AtomicBool::new(false);
    present_media_cancellable(store, request, origin, &not_cancelled)
}

pub fn present_media_cancellable(
    store: &mut StudioStore,
    request: &PresentRequest,
    origin: &str,
    cancelled: &AtomicBool,
) -> Result<Version, String> {
    if request.schema_version != super::SCHEMA_VERSION {
        return Err("schema_version doit être égal à 1.".into());
    }
    if request.request_id.trim().is_empty() {
        return Err("request_id est obligatoire pour rendre une présentation idempotente.".into());
    }
    if request.sha256.len() != 64
        || !request
            .sha256
            .bytes()
            .all(|value| value.is_ascii_hexdigit())
    {
        return Err("sha256 doit contenir une empreinte hexadécimale de 64 caractères.".into());
    }
    if request.artifact_id.is_some() == request.path.is_some() {
        return Err("Déclarez exactement un artifact_id ou un chemin local.".into());
    }
    if !matches!(origin, "agent" | "user") {
        return Err("L’origine doit être agent ou user.".into());
    }
    let project = store.active_project(&request.project_id)?;
    if project.archived {
        return Err("Un rendu ne peut pas être présenté dans un projet archivé.".into());
    }
    let mut normalized = request.clone();
    normalized.origin = origin.to_owned();
    if origin == "agent"
        && normalized
            .agent_id
            .as_deref()
            .is_none_or(|agent| agent.trim().is_empty())
    {
        return Err("Un agent doit déclarer agent_id avant de présenter une version.".into());
    }
    if let Some(existing) = store.existing_presentation(&normalized)? {
        return Ok(existing);
    }
    let source = if let Some(artifact_id) = request.artifact_id.as_deref() {
        let artifact = store
            .database
            .get_artifact(&request.project_id, artifact_id)?
            .ok_or("L’artefact source n’existe pas dans ce projet.")?;
        if !artifact.sha256.eq_ignore_ascii_case(&request.sha256) {
            return Err("sha256 ne correspond pas à l’artefact enregistré.".into());
        }
        crate::artifact_access::local_path(&artifact.storage_ref)?
    } else {
        request
            .path
            .as_ref()
            .unwrap()
            .canonicalize()
            .map_err(|error| format!("Le fichier local ne peut pas être ouvert : {error}"))?
    };
    if !source.is_file() {
        return Err("La source doit être un fichier vidéo.".into());
    }
    // Un fichier modifié pendant l'inspection est refusé plus loin : `add_presented_version`
    // compare l'empreinte de sa copie à celle-ci.
    let (source_hash, inspected) = std::thread::scope(|scope| {
        let hash = scope.spawn(|| hash_file_cancellable(&source, cancelled));
        let inspected = inspect_media_cancellable(&source, cancelled);
        let hash = hash
            .join()
            .unwrap_or_else(|_| Err("Le calcul d’empreinte du média s’est interrompu.".into()));
        (hash, inspected)
    });
    let source_hash = source_hash?;
    if !source_hash.eq_ignore_ascii_case(&request.sha256) {
        return Err("L’empreinte SHA-256 de la source ne correspond pas.".into());
    }
    let (info, _index) = inspected?;
    if cancelled.load(Ordering::Acquire) {
        return Err("La présentation du média a été annulée avant son enregistrement.".into());
    }
    store.add_presented_version(&normalized, &info, &source_hash, &source)
}

pub fn save_frame_proof(
    _store: &StudioStore,
    version: &Version,
    frame: FramePoint,
) -> Result<(PathBuf, String), String> {
    if frame.frame_index >= version.frame_count {
        return Err("L’image demandée dépasse le rendu.".into());
    }
    let source = PathBuf::from(&version.storage_path)
        .canonicalize()
        .map_err(|error| format!("Le fichier de la version n’est plus disponible : {error}"))?;
    if !hash_file(&source)?.eq_ignore_ascii_case(&version.sha256) {
        return Err("Le rendu a changé depuis sa présentation; aucune image de référence ne sera enregistrée.".into());
    }
    let bytes = extract_frame_png(&source, frame.frame_index)?;
    if !hash_file(&source)?.eq_ignore_ascii_case(&version.sha256) {
        return Err("Le rendu a changé pendant l’extraction; aucune image de référence ne sera enregistrée.".into());
    }
    let version_path = PathBuf::from(&version.storage_path);
    let version_dir = version_path.parent().ok_or("Dossier de version absent.")?;
    let proof_dir = version_dir.join("proofs");
    std::fs::create_dir_all(&proof_dir)
        .map_err(|error| format!("Impossible de créer le dossier des preuves : {error}"))?;
    let path = proof_dir.join(format!("frame-{:010}.png", frame.frame_index));
    let hash = format!("{:x}", Sha256::digest(&bytes));
    if path.exists() {
        if hash_file(&path)?.eq_ignore_ascii_case(&hash) {
            return Ok((path, hash));
        }
        std::fs::remove_file(&path).map_err(|error| {
            format!("L’ancienne image figée est invalide et ne peut pas être remplacée : {error}")
        })?;
    }
    let temporary = proof_dir.join(format!(
        "frame-{:010}-{}.tmp",
        frame.frame_index,
        uuid::Uuid::new_v4()
    ));
    let mut output = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|error| format!("Impossible de réserver l’image de référence : {error}"))?;
    output
        .write_all(&bytes)
        .and_then(|()| output.sync_all())
        .map_err(|error| {
            let _ = std::fs::remove_file(&temporary);
            format!("Impossible d’enregistrer l’image figée : {error}")
        })?;
    drop(output);
    match std::fs::hard_link(&temporary, &path) {
        Ok(()) => {
            let _ = std::fs::remove_file(&temporary);
        }
        Err(_) if path.exists() && hash_file(&path)?.eq_ignore_ascii_case(&hash) => {
            let _ = std::fs::remove_file(&temporary);
        }
        Err(error) => {
            let _ = std::fs::remove_file(&temporary);
            return Err(format!(
                "Impossible de publier l’image de référence : {error}"
            ));
        }
    }
    Ok((path, hash))
}

pub fn hash_file(path: &Path) -> Result<String, String> {
    let not_cancelled = AtomicBool::new(false);
    hash_file_cancellable(path, &not_cancelled)
}

pub fn hash_file_cancellable(path: &Path, cancelled: &AtomicBool) -> Result<String, String> {
    if cancelled.load(Ordering::Acquire) {
        return Err("Le calcul d’empreinte du média a été annulé.".into());
    }
    let mut input = File::open(path)
        .map_err(|error| format!("Impossible de lire {} : {error}", path.display()))?;
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        if cancelled.load(Ordering::Acquire) {
            return Err("Le calcul d’empreinte du média a été annulé.".into());
        }
        let count = input
            .read(&mut buffer)
            .map_err(|error| format!("Échec de lecture de {} : {error}", path.display()))?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(format!("{:x}", digest.finalize()))
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::atomic::AtomicBool;
    use std::sync::atomic::Ordering;

    use super::{
        FrameIndex, FramePoint, hash_file_cancellable, inspect_media_header_cancellable,
        packets_are_frames, parse_frame_pts,
    };

    #[test]
    fn packets_index_a_video_only_when_none_is_reordered_or_discarded() {
        assert!(packets_are_frames(b"0,K__\r\n512,___\r\n1024,___\r\n"));
        assert!(
            !packets_are_frames(b"0,K__\n1536,___\n512,___\n1024,___\n"),
            "images B"
        );
        assert!(
            !packets_are_frames(b"-512,KD_\n0,___\n512,___\n"),
            "image écartée"
        );
        assert!(
            !packets_are_frames(b"0,K__\nN/A,___\n"),
            "horodatage absent"
        );
        assert!(!packets_are_frames(b""));
    }

    #[test]
    fn nearest_frame_uses_decoded_timestamps_and_prefers_earlier_ties() {
        let index = FrameIndex {
            points: vec![
                FramePoint {
                    frame_index: 0,
                    pts: 0,
                    timestamp_us: 0,
                },
                FramePoint {
                    frame_index: 1,
                    pts: 41,
                    timestamp_us: 41_000,
                },
                FramePoint {
                    frame_index: 2,
                    pts: 99,
                    timestamp_us: 99_000,
                },
            ],
        };
        assert_eq!(index.nearest(-1.0).unwrap().frame_index, 0);
        assert_eq!(index.nearest(0.070).unwrap().frame_index, 1);
        assert_eq!(index.nearest(0.071).unwrap().frame_index, 2);
        assert!(index.nearest(f64::NAN).is_none());
    }

    #[test]
    fn frame_enumeration_stops_when_cancelled_before_parsing() {
        let cancelled = AtomicBool::new(true);
        let error = parse_frame_pts(b"0\n1\n", 1, 30, &cancelled).unwrap_err();
        assert!(error.contains("annulée"));
    }

    #[test]
    fn file_hash_stops_before_open_when_cancelled() {
        let cancelled = AtomicBool::new(true);
        let error = hash_file_cancellable(Path::new("missing-media.mp4"), &cancelled).unwrap_err();
        assert!(error.contains("annulé"));
        assert!(cancelled.load(Ordering::Acquire));
    }

    #[test]
    fn header_probe_checks_cancellation_before_touching_the_path() {
        let cancelled = AtomicBool::new(true);
        let error = inspect_media_header_cancellable(Path::new("missing-media.mp4"), &cancelled)
            .unwrap_err();
        assert!(error.contains("annulée"));
    }

    #[test]
    fn header_probe_reads_duration_and_dimensions_without_a_frame_index() {
        let path = std::env::temp_dir().join(format!(
            "track-content-header-probe-{}.mp4",
            uuid::Uuid::new_v4()
        ));
        let generated = crate::system_command::background_command("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=c=black:s=64x48:r=25:d=1",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
            ])
            .arg(&path)
            .output();
        if !generated.is_ok_and(|output| output.status.success()) {
            // No H.264 encoder on this machine: the contract below still holds,
            // but there is nothing real to probe.
            let _ = std::fs::remove_file(&path);
            return;
        }

        let cancelled = AtomicBool::new(false);
        let header = inspect_media_header_cancellable(&path, &cancelled).unwrap();
        assert!(header.duration_us > 0);
        assert_eq!(header.width, 64);
        assert_eq!(header.height, 48);
        assert_eq!((header.fps_num, header.fps_den), (25, 1));
        assert!(header.time_base_num > 0 && header.time_base_den > 0);
        let _ = std::fs::remove_file(path);
    }
}
