//! Page de scène pilotée par l'export : session durable, images extraites, encodage en flux.
//!
//! Le composant navigateur livré avec Desktop peint hors écran et rend des pixels bruts. S'il est
//! absent ou trop ancien, un Edge isolé prend le relais, plus lentement, avec la même page.
use super::ExportRuntime;
use super::super::composition::{Composition, CompositionAssetKind};
use super::base_filters::{EXACT_SCALE, TAG_SRGB, video_frames};
use super::media_facts::MediaFacts;
use super::osr_pipe::{FrameSpec, PacketStream, SINK_CLOSED, pump_frames};
use super::process::{ExportProcesses, collect_stderr};
use super::span_compiler::{ExportSpan, FrameGrid};
use super::span_job::{ExtractedFrames, file_url};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub const EDGE_PAINTER: &str = "edge";
const STAGE_PAGE: &str = "tc-osr-stage.html";
const EDGE_WORKER: &str = "tc-osr-overlay-worker.mjs";
/// Une image extraite n'a pas besoin de dépasser de plus de 25 % la taille affichée.
const EXTRACTION_HEADROOM: f64 = 1.25;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Transport {
    /// Peinture hors écran du composant CEF, pixels BGRA bruts.
    Capture,
    /// Edge isolé et captures PNG.
    Edge,
}

struct SceneSession {
    child: Child,
    packets: PacketStream,
    transport: Transport,
}

impl SceneSession {
    fn open(
        runtime: &ExportRuntime,
        transport: Transport,
        processes: &ExportProcesses,
        profile: &Path,
    ) -> Result<Self, String> {
        let page = runtime.resources.join(STAGE_PAGE);
        let mut command = match (transport, &runtime.capture) {
            (Transport::Capture, Some(browser)) => {
                let mut command = crate::system_command::background_command(browser);
                let profile = crate::runtime_paths::external_process_path(profile);
                command
                    .arg(format!("--track-offscreen-capture={}", profile.display()))
                    .arg(format!("--track-capture-page={}", file_url(&page)));
                if let Some(directory) = browser.parent() {
                    command.current_dir(directory);
                }
                command
            }
            _ => {
                let mut command = crate::system_command::background_command(&runtime.node);
                command.arg(runtime.resources.join(EDGE_WORKER));
                command
            }
        };
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child = processes.spawn(&mut command, "Moteur de scène")?;
        let stdout = child.stdout.take().ok_or("Sortie du moteur de scène inaccessible.")?;
        Ok(Self {
            child,
            packets: PacketStream::start(stdout),
            transport,
        })
    }

    fn submit(&mut self, job: &Path, (width, height): (u32, u32)) -> Result<(), String> {
        let line = match self.transport {
            Transport::Capture => json!({ "jobUrl": file_url(job), "width": width, "height": height }),
            Transport::Edge => json!({ "jobPath": job }),
        };
        let stdin = self.child.stdin.as_mut().ok_or("Entrée du moteur de scène fermée.")?;
        writeln!(stdin, "{line}")
            .and_then(|()| stdin.flush())
            .map_err(|error| format!("Le moteur de scène ne répond plus : {error}"))
    }
}

impl Drop for SceneSession {
    /// Fermer l'entrée demande une sortie propre ; un moteur bloqué est arrêté.
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let deadline = Instant::now() + Duration::from_secs(5);
        while matches!(self.child.try_wait(), Ok(None)) {
            if Instant::now() > deadline {
                let _ = self.child.kill();
                let _ = self.child.wait();
                break;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }
}

/// Peint des segments l'un après l'autre avec la même page, donc sans relancer de navigateur.
pub struct ScenePainter<'a> {
    runtime: &'a ExportRuntime,
    processes: &'a ExportProcesses,
    work_dir: PathBuf,
    transport: Transport,
    session: Option<SceneSession>,
}

impl<'a> ScenePainter<'a> {
    pub fn new(runtime: &'a ExportRuntime, processes: &'a ExportProcesses, work_dir: PathBuf) -> Self {
        Self {
            runtime,
            processes,
            work_dir,
            transport: if runtime.capture.is_some() { Transport::Capture } else { Transport::Edge },
            session: None,
        }
    }

    /// Moteur qui peint réellement, noté avec chaque segment.
    pub fn name(&self) -> &'static str {
        match self.transport {
            Transport::Capture => "cef",
            Transport::Edge => EDGE_PAINTER,
        }
    }

    /// Peint `job` et envoie ses images à l'entrée standard de la commande FFmpeg préparée.
    pub fn paint(
        &mut self,
        job: &Value,
        spec: FrameSpec,
        encoder: &dyn Fn() -> Command,
        advanced: &dyn Fn(u32),
    ) -> Result<u32, String> {
        std::fs::create_dir_all(&self.work_dir).map_err(|error| error.to_string())?;
        let path = self.work_dir.join("segment.json");
        std::fs::write(&path, job.to_string())
            .map_err(|error| format!("Description d’un segment impossible à écrire : {error}"))?;
        let started = std::cell::Cell::new(false);
        let watched = |frames: u32| {
            started.set(true);
            advanced(frames);
        };
        let first = self.attempt(&path, spec, encoder, &watched);
        // Un composant qui ne démarre pas sur ce poste ne doit pas empêcher l'export.
        if first.is_err()
            && self.transport == Transport::Capture
            && !started.get()
            && !self.processes.is_stopped()
        {
            self.transport = Transport::Edge;
            return self.attempt(&path, spec, encoder, advanced).map_err(|second| {
                let reason = first.unwrap_err();
                if second == reason { second } else { format!("{second} (composant intégré : {reason})") }
            });
        }
        first
    }

    fn attempt(
        &mut self,
        job: &Path,
        spec: FrameSpec,
        encoder: &dyn Fn() -> Command,
        advanced: &dyn Fn(u32),
    ) -> Result<u32, String> {
        // Une erreur laisse la page au milieu d'un segment : sa session n'est pas réutilisée.
        let mut session = match self.session.take() {
            Some(session) => session,
            None => {
                let profile = self.work_dir.join("profil");
                SceneSession::open(self.runtime, self.transport, self.processes, &profile)?
            }
        };
        session.submit(job, spec.size)?;
        let mut command = encoder();
        command.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
        let mut child = self.processes.spawn(&mut command, "Encodage d’un segment")?;
        let diagnostics = collect_stderr(&mut child);
        let mut sink = child.stdin.take().ok_or("Entrée de FFmpeg inaccessible.")?;
        let stopped = || self.processes.is_stopped();
        let pumped = pump_frames(&session.packets, &mut sink, spec, &stopped, advanced);
        drop(sink);
        let encoded = self.processes.finish(child, diagnostics, "Encodage d’un segment");
        match &pumped {
            // Tube rompu : FFmpeg a échoué le premier, son diagnostic explique la panne.
            Err(error) if error.starts_with(SINK_CLOSED) => return encoded.and(pumped),
            Err(_) => return pumped,
            Ok(_) => {}
        }
        encoded?;
        self.session = Some(session);
        pumped
    }

    /// Extrait les images des vidéos visibles dans un segment composite, déjà recadencées.
    pub fn extract_videos(
        &self,
        reduced: &Composition,
        span: &ExportSpan,
        output_size: (u32, u32),
        facts: &HashMap<String, MediaFacts>,
    ) -> Result<BTreeMap<String, ExtractedFrames>, String> {
        let grid = FrameGrid::of(reduced);
        let mut extracted = BTreeMap::new();
        for (index, clip) in reduced.video_clips.iter().enumerate() {
            let asset = reduced
                .asset(&clip.asset_id)
                .filter(|asset| asset.kind == CompositionAssetKind::Video)
                .ok_or_else(|| format!("Le média du plan « {} » est introuvable.", clip.clip_id))?;
            let joined = reduced.clip_transitions.iter().any(|transition| {
                transition.from_clip_id == clip.clip_id || transition.to_clip_id == clip.clip_id
            });
            let (first, last) = if joined {
                (span.start_frame, span.end_frame)
            } else {
                (
                    grid.first_frame_at(clip.start_us).max(span.start_frame),
                    grid.first_frame_at(clip.start_us + clip.duration_us).min(span.end_frame),
                )
            };
            if last <= first {
                continue;
            }
            let media = facts.get(&clip.asset_id).cloned().unwrap_or_default();
            let folder = self.work_dir.join(format!("plan-{index}"));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
            let (input, graph) = video_frames(reduced, &clip.clip_id, &asset.path, first, last - first);
            let mut command = crate::system_command::background_command(&self.runtime.ffmpeg);
            command.args(["-hide_banner", "-nostdin", "-y", "-loglevel", "error"]);
            if media.has_alpha {
                // Le décodeur par défaut ignore la transparence des WebM.
                let decoder = match media.codec.as_str() {
                    "vp9" => Some("libvpx-vp9"),
                    "vp8" => Some("libvpx"),
                    _ => None,
                };
                if let Some(decoder) = decoder {
                    command.args(["-c:v", decoder]);
                }
            }
            let extension = if media.has_alpha { "png" } else { "jpg" };
            let filter = format!("{graph}{}[images]", extraction_filter(&media, output_size));
            command
                .args(input)
                .args(["-filter_complex", &filter, "-map", "[images]", "-an"])
                .args(["-frames:v", &(last - first).to_string(), "-threads", "0"]);
            if !media.has_alpha {
                command.args(["-q:v", "2", "-color_range", "pc"]);
            }
            // Chemin relatif : un « % » dans le dossier temporaire ne fausse pas la numérotation.
            command.args(["-f", "image2", &format!("%06d.{extension}")]).current_dir(&folder);
            self.processes.run(&mut command, "Extraction d’un plan")?;
            let frames = ExtractedFrames {
                pattern: format!("{}/{{n}}.{extension}", file_url(&folder)),
                first_frame: first,
                count: last - first,
            };
            extracted.insert(clip.clip_id.clone(), frames);
        }
        Ok(extracted)
    }

    pub fn discard_videos(&self, reduced: &Composition) {
        for index in 0..reduced.video_clips.len() {
            let _ = std::fs::remove_dir_all(self.work_dir.join(format!("plan-{index}")));
        }
    }
}

/// Réduction éventuelle et couleur des images extraites. Chromium lit un JPEG en BT.601 étendu.
fn extraction_filter(media: &MediaFacts, (width, height): (u32, u32)) -> String {
    let (media_w, media_h) = (f64::from(media.width.max(1)), f64::from(media.height.max(1)));
    let cover = (f64::from(width) / media_w).max(f64::from(height) / media_h);
    let scale = cover * EXTRACTION_HEADROOM;
    let size = if media.width > 0 && scale < 1.0 {
        let even = |value: f64| ((value * scale / 2.0).round() as u32 * 2).max(2);
        format!("{}:{}:", even(media_w), even(media_h))
    } else {
        String::new()
    };
    let matrix = media.color_matrix();
    if media.has_alpha {
        format!(",scale={size}in_color_matrix={matrix}:out_range=pc:{EXACT_SCALE},format=rgba,{TAG_SRGB}")
    } else {
        format!(
            ",scale={size}in_color_matrix={matrix}:out_color_matrix=bt601:out_range=pc:{EXACT_SCALE},\
             format=yuvj444p"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extraction_only_shrinks_oversized_sources() {
        let media = |width, height| MediaFacts { width, height, ..MediaFacts::default() };
        let filter = extraction_filter(&media(3840, 2160), (1920, 1080));
        assert!(filter.starts_with(",scale=2400:1350:in_color_matrix=bt709"), "{filter}");
        let filter = extraction_filter(&media(1920, 1080), (1920, 1080));
        assert!(filter.starts_with(",scale=in_color_matrix=bt709:out_color_matrix=bt601"), "{filter}");
        let mut transparent = media(640, 360);
        transparent.has_alpha = true;
        assert!(extraction_filter(&transparent, (1920, 1080)).ends_with(&format!("format=rgba,{TAG_SRGB}")));
    }
}
