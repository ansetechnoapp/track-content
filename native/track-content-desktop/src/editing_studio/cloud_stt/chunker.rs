//! Pré-encodage Opus 32 kbps, découpe déterministe et fusion des tranches.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::editing_studio::auto_captions::CaptionSegment;

pub const LONG_CHUNK_MS: i64 = 720_000;
pub const CLOUDFLARE_CHUNK_MS: i64 = 300_000;
pub const FALLBACK_OVERLAP_MS: i64 = 2_000;
/// Un silence n'est retenu qu'après cette part de la tranche, pour éviter les tranches trop courtes.
const MIN_CUT_RATIO: f64 = 0.65;
const MAX_FFMPEG_LOG_BYTES: usize = 4 * 1024 * 1024;
/// Nombre de mots comparés de part et d'autre d'une jonction (2 s de parole au plus).
const BOUNDARY_WORDS: usize = 12;

/// Dossier temporaire supprimé quoi qu'il arrive.
pub struct TempDirCleanup(PathBuf);

impl TempDirCleanup {
    pub fn create(prefix: &str) -> Result<Self, String> {
        let dir = std::env::temp_dir().join(format!("{prefix}_{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).map_err(|e| format!("create tmp dir: {e}"))?;
        Ok(Self(dir))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirCleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeechCodec {
    Opus,
    Aac,
    Mp3,
}

impl SpeechCodec {
    pub fn id(self) -> &'static str {
        match self {
            Self::Opus => "libopus",
            Self::Aac => "aac",
            Self::Mp3 => "libmp3lame",
        }
    }

    pub fn file_name(self) -> &'static str {
        match self {
            Self::Opus => "speech.ogg",
            Self::Aac => "speech.m4a",
            Self::Mp3 => "speech.mp3",
        }
    }

    pub fn mime_type(self) -> &'static str {
        match self {
            Self::Opus => "audio/ogg",
            Self::Aac => "audio/m4a",
            Self::Mp3 => "audio/mpeg",
        }
    }

    pub fn encode_args(self, source: &str, output: &str) -> Vec<String> {
        let mut args = vec!["-y", "-i", source, "-vn", "-ar", "16000", "-ac", "1", "-c:a"];
        args.extend([self.id(), "-b:a", "32k"]);
        if self == Self::Opus {
            args.extend(["-application", "voip"]);
        }
        args.push(output);
        args.into_iter().map(str::to_owned).collect()
    }
}

/// Choisit le codec dans la sortie de `ffmpeg -encoders` : Opus, puis AAC, puis MP3.
pub fn select_speech_codec(encoders: &str) -> Option<SpeechCodec> {
    let available: Vec<&str> = encoders
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1))
        .collect();
    [SpeechCodec::Opus, SpeechCodec::Aac, SpeechCodec::Mp3]
        .into_iter()
        .find(|codec| available.contains(&codec.id()))
}

fn run_media(program: &str, args: &[String]) -> Result<crate::worker::ScheduledMediaOutput, String> {
    let output = crate::worker::run_scheduled_media_command(program, args, MAX_FFMPEG_LOG_BYTES)?;
    if output.status == 0 {
        return Ok(output);
    }
    let log = String::from_utf8_lossy(&output.stderr);
    let detail = log.lines().rev().find(|line| !line.trim().is_empty());
    Err(format!(
        "{program} a échoué (code {}) : {}",
        output.status,
        detail.unwrap_or("aucun détail").trim()
    ))
}

fn detect_speech_codec() -> Result<SpeechCodec, String> {
    static CODEC: OnceLock<SpeechCodec> = OnceLock::new();
    if let Some(codec) = CODEC.get() {
        return Ok(*codec);
    }
    let output = run_media("ffmpeg", &["-hide_banner".to_owned(), "-encoders".to_owned()])?;
    let codec = select_speech_codec(&String::from_utf8_lossy(&output.stdout))
        .ok_or_else(|| "FFmpeg ne propose ni Opus, ni AAC, ni MP3.".to_owned())?;
    Ok(*CODEC.get_or_init(|| codec))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioChunkPlan {
    pub start_ms: i64,
    pub end_ms: i64,
}

impl AudioChunkPlan {
    pub fn duration_ms(self) -> i64 {
        self.end_ms - self.start_ms
    }
}

/// Coupe au dernier silence situé entre 65 % et 100 % de la tranche ; sans silence, coupe à la
/// durée maximale et fait reculer la tranche suivante de `fallback_overlap_ms`.
pub fn plan_audio_chunks(
    total_duration_ms: i64,
    silence_midpoints_ms: &[i64],
    max_chunk_ms: i64,
    fallback_overlap_ms: i64,
) -> Vec<AudioChunkPlan> {
    let total = total_duration_ms.max(0);
    let max_chunk = max_chunk_ms.max(1_000);
    let earliest_cut = (max_chunk as f64 * MIN_CUT_RATIO) as i64;
    // Le recul reste inférieur à la moitié d'une tranche : le curseur avance toujours.
    let overlap = fallback_overlap_ms.clamp(0, max_chunk / 2);
    let mut chunks = Vec::new();
    let mut cursor = 0i64;
    while total - cursor > max_chunk {
        let limit = cursor + max_chunk;
        let silence = silence_midpoints_ms
            .iter()
            .copied()
            .filter(|ms| (cursor + earliest_cut..=limit).contains(ms))
            .max();
        let end_ms = silence.unwrap_or(limit);
        chunks.push(AudioChunkPlan {
            start_ms: cursor,
            end_ms,
        });
        cursor = if silence.is_some() { end_ms } else { end_ms - overlap };
    }
    chunks.push(AudioChunkPlan {
        start_ms: cursor,
        end_ms: total,
    });
    chunks
}

/// Milieux des silences rapportés par `silencedetect`, en millisecondes.
pub fn parse_silence_midpoints_ms(log: &str) -> Vec<i64> {
    let value_after = |line: &str, marker: &str| -> Option<f64> {
        let rest = &line[line.find(marker)? + marker.len()..];
        rest.split_whitespace().next()?.parse().ok()
    };
    let mut midpoints = Vec::new();
    let mut open_start: Option<f64> = None;
    for line in log.lines() {
        if let Some(start) = value_after(line, "silence_start:") {
            open_start = Some(start.max(0.0));
        }
        if let Some(end) = value_after(line, "silence_end:")
            && let Some(start) = open_start.take()
        {
            midpoints.push(((start + end) * 500.0).round() as i64);
        }
    }
    midpoints
}

/// Voix compressée, réutilisée par tous les fournisseurs d'une même cascade.
pub struct PreparedAudio {
    dir: TempDirCleanup,
    path: PathBuf,
    pub codec: SpeechCodec,
    pub duration_ms: i64,
    silence_midpoints_ms: OnceLock<Vec<i64>>,
}

impl PreparedAudio {
    pub fn encode(source: &Path) -> Result<Self, String> {
        let codec = detect_speech_codec()?;
        let dir = TempDirCleanup::create("tc_cloud_stt")?;
        let path = dir.path().join(codec.file_name());
        run_media(
            "ffmpeg",
            &codec.encode_args(&source.to_string_lossy(), &path.to_string_lossy()),
        )?;
        let duration_ms = probe_duration_ms(&path)?;
        Ok(Self {
            dir,
            path,
            codec,
            duration_ms,
            silence_midpoints_ms: OnceLock::new(),
        })
    }

    pub fn plan(&self, max_chunk_ms: i64) -> Result<Vec<AudioChunkPlan>, String> {
        if self.duration_ms <= max_chunk_ms {
            return Ok(plan_audio_chunks(self.duration_ms, &[], max_chunk_ms, 0));
        }
        if self.silence_midpoints_ms.get().is_none() {
            let _ = self.silence_midpoints_ms.set(self.detect_silences()?);
        }
        let midpoints = self.silence_midpoints_ms.get().map_or(&[][..], Vec::as_slice);
        Ok(plan_audio_chunks(
            self.duration_ms,
            midpoints,
            max_chunk_ms,
            FALLBACK_OVERLAP_MS,
        ))
    }

    fn detect_silences(&self) -> Result<Vec<i64>, String> {
        let args = [
            "-hide_banner",
            "-nostats",
            "-i",
            &self.path.to_string_lossy(),
            "-af",
            "silencedetect=noise=-32dB:d=0.45",
            "-f",
            "null",
            "-",
        ]
        .map(str::to_owned);
        let output = run_media("ffmpeg", &args)?;
        Ok(parse_silence_midpoints_ms(&String::from_utf8_lossy(
            &output.stderr,
        )))
    }

    /// Octets d'une tranche. La voix entière est lue telle quelle, sans découpe.
    pub fn chunk_bytes(&self, chunk: AudioChunkPlan) -> Result<Vec<u8>, String> {
        let read = |path: &Path| {
            std::fs::read(path).map_err(|e| format!("Lecture de la tranche audio impossible : {e}"))
        };
        if chunk.start_ms == 0 && chunk.end_ms >= self.duration_ms {
            return read(&self.path);
        }
        let output = self.dir.path().join(format!(
            "chunk_{}_{}",
            chunk.start_ms,
            self.codec.file_name()
        ));
        run_media("ffmpeg", &split_args(&self.path, chunk, &output))?;
        let bytes = read(&output);
        let _ = std::fs::remove_file(&output);
        bytes
    }
}

/// `-ss` est placé après `-i` : en copie de flux Ogg, une recherche avant l'entrée s'aligne sur
/// une page et décale toute la tranche (0,36 s mesuré, contre 0,02 s ainsi).
pub fn split_args(source: &Path, chunk: AudioChunkPlan, output: &Path) -> Vec<String> {
    let seconds = |ms: i64| format!("{:.3}", ms as f64 / 1_000.0);
    vec![
        "-y".to_owned(),
        "-i".to_owned(),
        source.to_string_lossy().into_owned(),
        "-ss".to_owned(),
        seconds(chunk.start_ms),
        "-t".to_owned(),
        seconds(chunk.duration_ms()),
        "-c".to_owned(),
        "copy".to_owned(),
        output.to_string_lossy().into_owned(),
    ]
}

fn probe_duration_ms(path: &Path) -> Result<i64, String> {
    let args = [
        "-v",
        "error",
        "-show_entries",
        "format=duration",
        "-of",
        "default=noprint_wrappers=1:nokey=1",
        &path.to_string_lossy(),
    ]
    .map(str::to_owned);
    let output = run_media("ffprobe", &args)?;
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
        .map(|seconds| (seconds * 1_000.0).ceil() as i64)
        .ok_or_else(|| "Durée audio illisible après le pré-encodage.".to_owned())
}

fn normalized_word(word: &str) -> String {
    word.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Nombre de mots en tête de `next` déjà prononcés à la fin de `previous`.
fn repeated_prefix_len(previous: &[String], next: &[String]) -> usize {
    (1..=previous.len().min(next.len()))
        .rev()
        .find(|&len| previous[previous.len() - len..] == next[..len])
        .unwrap_or(0)
}

/// Recale chaque tranche sur son décalage (µs) et retire ce qui a été entendu deux fois dans le
/// chevauchement. Seuls les segments qui recouvrent la tranche précédente sont touchés.
pub fn merge_chunk_segments(chunks: &[(i64, Vec<CaptionSegment>)]) -> Vec<CaptionSegment> {
    let mut merged: Vec<CaptionSegment> = Vec::new();
    for (offset_us, segments) in chunks {
        let boundary_us = merged.iter().map(|seg| seg.end_us).max().unwrap_or(0);
        let mut tail: Vec<String> = merged
            .iter()
            .rev()
            .flat_map(|seg| seg.text.split_whitespace().rev())
            .map(normalized_word)
            .filter(|word| !word.is_empty())
            .take(BOUNDARY_WORDS)
            .collect();
        tail.reverse();
        for segment in segments {
            let mut start_us = segment.start_us + offset_us;
            let end_us = segment.end_us + offset_us;
            let mut text = segment.text.clone();
            if !merged.is_empty() && start_us < boundary_us {
                if end_us <= boundary_us {
                    continue;
                }
                let words: Vec<&str> = text.split_whitespace().collect();
                let head: Vec<String> = words
                    .iter()
                    .take(BOUNDARY_WORDS)
                    .map(|word| normalized_word(word))
                    .collect();
                let repeated = repeated_prefix_len(&tail, &head);
                text = words[repeated..].join(" ");
                start_us = boundary_us;
            }
            if !text.is_empty() {
                merged.push(CaptionSegment {
                    start_us,
                    end_us,
                    text,
                });
            }
        }
    }
    merged
}
