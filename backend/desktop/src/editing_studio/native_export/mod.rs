//! Export maître natif : FFmpeg assemble, la page de scène partagée peint les calques.
//!
//! Le montage est découpé en segments ([`span_compiler`]). Chacun est rendu une fois, rangé dans
//! un cache adressé par contenu ([`span_cache`]), puis recopié tel quel dans le MP4 final. Le son
//! est rendu à part, d'un seul tenant ([`audio_master`]).
mod audio_master;
mod base_filters;
mod color_lut;
mod delivery;
pub mod encoder_probe;
mod ffmpeg_assembler;
mod media_facts;
mod osr_composite;
mod osr_pipe;
mod process;
pub mod span_cache;
mod span_compiler;
mod span_job;

pub use audio_master::AudioMode;
pub use delivery::{
    CompletedRender, TargetFrame, completed_report, extract_target_frames, preview_size,
    transcode_lightweight_mp4,
};
pub use process::CANCELLED;

use super::composition::{Composition, CompositionAsset};
use audio_master::{AudioRenderer, AudioSource, Loudness, collect_sources};
use encoder_probe::{H264EncoderProfile, probe_best_h264_encoder};
use ffmpeg_assembler::{SpanRenderer, SpanTask, assemble, needs_probe};
use media_facts::{MediaFacts, asset_is_opaque, file_stamp, probe};
use osr_composite::{EDGE_PAINTER, ScenePainter};
use process::ExportProcesses;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use span_cache::{SPAN_CACHE_DIR, SpanCache, SpanSlot};
use span_compiler::{FrameGrid, SpanClass, SpanPlan, compile_span_plan};
use span_job::{span_composition, span_signature};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

/// À changer dès qu'une même composition doit donner une autre image ou un autre son.
pub const NATIVE_ENGINE_VERSION: &str = "native-unified-1";
const WORK_PREFIX: &str = "tc-native-export-";
const ABANDONED_WORK_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

pub struct NativeRenderRequest<'a> {
    pub composition: &'a Composition,
    /// Plage du montage ; tout le montage si absente.
    pub range_us: Option<(i64, i64)>,
    pub output: &'a Path,
    /// Dossier de la composition, qui porte `.cache/spans`.
    pub composition_root: &'a Path,
    /// Taille de sortie d'un extrait ; celle du montage si absente.
    pub output_size: Option<(u32, u32)>,
    pub audio: AudioMode,
}

/// Étape annoncée pendant un export ; `done` va de 0 à 1 quand des images avancent.
pub struct ExportStep {
    pub message: String,
    pub done: Option<f32>,
}

/// Durées réelles (ms) par phase de l'export natif, recopiées dans le reçu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExportTimingsMs {
    pub total_ms: u64,
    pub probe_ms: u64,
    pub spans_ms: u64,
    pub audio_ms: u64,
    pub assemble_ms: u64,
}

/// Compte rendu d'un export réussi, recopié dans le reçu du rendu.
#[derive(Clone, Debug, PartialEq)]
pub struct NativeRenderOutcome {
    pub encoder: String,
    pub hardware: bool,
    pub width: u32,
    pub height: u32,
    pub frames: u32,
    pub start_us: i64,
    pub end_us: i64,
    pub spans: SpanCounts,
    pub timings: ExportTimingsMs,
    pub size_bytes: u64,
    pub sha256: String,
    /// Sonie intégrée (LUFS) et crête vraie (dBTP) du fichier final, pour un export maître sonore.
    pub loudness: Option<(f64, f64)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpanCounts {
    pub class_a: u32,
    pub class_b: u32,
    pub class_c: u32,
    pub reused: u32,
    /// Peints par Edge, faute de composant CEF.
    pub edge_fallback: u32,
}

fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

impl NativeRenderOutcome {
    pub fn receipt(&self) -> Value {
        json!({
            "encoder": self.encoder,
            "hardwareEncoder": self.hardware,
            "width": self.width,
            "height": self.height,
            "frames": self.frames,
            "spans": {
                "classA": self.spans.class_a,
                "classB": self.spans.class_b,
                "classC": self.spans.class_c,
                "reused": self.spans.reused,
                "edgeFallback": self.spans.edge_fallback,
            },
            "timingsMs": {
                "total": self.timings.total_ms,
                "probe": self.timings.probe_ms,
                "spans": self.timings.spans_ms,
                "audio": self.timings.audio_ms,
                "assemble": self.timings.assemble_ms,
            },
            "integratedLoudnessLufs": self.loudness.map(|(integrated, _)| integrated),
            "truePeakDbtp": self.loudness.map(|(_, peak)| peak),
        })
    }
}

/// Outils livrés avec Desktop dont l'export a besoin.
pub struct ExportRuntime {
    ffmpeg: PathBuf,
    ffprobe: PathBuf,
    node: PathBuf,
    /// Dossier `motion-runtimes` : page de scène, moteur partagé, repli Edge.
    resources: PathBuf,
    /// Composant navigateur, s'il sait peindre hors écran pour l'export.
    capture: Option<PathBuf>,
}

impl ExportRuntime {
    pub fn locate() -> Result<Self, String> {
        let executable = std::env::current_exe()
            .map_err(|error| format!("Impossible de localiser l’application Desktop : {error}"))?;
        let root = crate::runtime_paths::distribution_root(&executable)?;
        let runtime = crate::runtime_paths::resolve_runtime_dir(&root)
            .ok_or("Le dossier runtime de Desktop est introuvable.")?;
        let tool = |name: &str| {
            let path = runtime.join(name);
            if path.is_file() {
                Ok(path)
            } else {
                Err(format!("Outil d’export absent : {}.", path.display()))
            }
        };
        let resources = crate::runtime_paths::resolve_motion_runtimes_dir(&root)
            .ok_or("Le moteur de scène de Desktop est introuvable.")?;
        let browser = runtime.join("cef/154.0.34");
        Ok(Self {
            ffmpeg: tool("ffmpeg.exe")?,
            ffprobe: tool("ffprobe.exe")?,
            node: tool("node.exe")?,
            capture: supports_capture(&browser).then(|| browser.join("track-content-browser.exe")),
            resources,
        })
    }

    pub fn ffmpeg(&self) -> &Path {
        &self.ffmpeg
    }

    /// Empreinte de la page et du moteur partagé : elle entre dans la clé des segments peints.
    fn stage_fingerprint(&self) -> Result<String, String> {
        let mut hasher = Sha256::new();
        for name in ["tc-scene-engine.js", "tc-osr-stage.html"] {
            let path = self.resources.join(name);
            hasher.update(std::fs::read(&path).map_err(|error| {
                format!("Moteur de scène absent : {} ({error}). Lancer pnpm build.", path.display())
            })?);
        }
        Ok(format!("{:x}", hasher.finalize()))
    }
}

/// Version du moteur telle qu'elle doit entrer dans la clé d'un fichier précalculé.
pub fn engine_fingerprint() -> Result<String, String> {
    let stage = ExportRuntime::locate()?.stage_fingerprint()?;
    Ok(format!("{NATIVE_ENGINE_VERSION}|{stage}"))
}

fn supports_capture(browser: &Path) -> bool {
    let manifest: Value = std::fs::read(browser.join("runtime.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    manifest["offscreen_capture"] == true && browser.join("track-content-browser.exe").is_file()
}

/// Dossier temporaire de l'export, effacé quoi qu'il arrive.
struct WorkDir(PathBuf);

impl WorkDir {
    fn create() -> Result<Self, String> {
        let parent = std::env::temp_dir();
        remove_abandoned(&parent);
        let path = parent.join(format!("{WORK_PREFIX}{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&path)
            .map_err(|error| format!("Dossier de travail de l’export inaccessible : {error}"))?;
        Ok(Self(path))
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Un arrêt brutal de Desktop laisse ses images extraites : l'export suivant les retire.
fn remove_abandoned(parent: &Path) {
    for entry in std::fs::read_dir(parent).into_iter().flatten().flatten() {
        let ours = entry.file_name().to_string_lossy().starts_with(WORK_PREFIX);
        let age = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| SystemTime::now().duration_since(modified).ok());
        if ours && age.is_some_and(|age| age > ABANDONED_WORK_AFTER) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Rend `request` et rend compte de sa progression.
///
/// `tick` est appelé dix fois par seconde dans le fil appelant, avec le dernier message éventuel.
/// Une erreur de sa part, ou `cancel`, arrête aussitôt tous les processus de l'export.
pub fn execute_native_unified_render(
    request: &NativeRenderRequest,
    cancel: &AtomicBool,
    tick: &mut dyn FnMut(Option<ExportStep>) -> Result<(), String>,
) -> Result<NativeRenderOutcome, String> {
    let runtime = ExportRuntime::locate()?;
    let processes = ExportProcesses::new()?;
    std::thread::scope(|scope| {
        let (messages, inbox) = channel();
        let export = Export {
            request,
            runtime: &runtime,
            processes: &processes,
            messages: Mutex::new(messages),
        };
        let job = scope.spawn(move || export.run());
        let mut refused = None;
        loop {
            let message = match inbox.recv_timeout(Duration::from_millis(100)) {
                Ok(message) => Some(message),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            };
            if refused.is_none() {
                refused = tick(message).err();
            }
            if refused.is_some() || cancel.load(Ordering::Acquire) {
                processes.stop();
            }
        }
        let outcome = job
            .join()
            .unwrap_or_else(|_| Err("L’export s’est arrêté sur une erreur interne.".into()));
        match refused {
            Some(error) => Err(error),
            None if cancel.load(Ordering::Acquire) => Err(CANCELLED.into()),
            None => outcome,
        }
    })
}

struct Export<'a> {
    request: &'a NativeRenderRequest<'a>,
    runtime: &'a ExportRuntime,
    processes: &'a ExportProcesses,
    messages: Mutex<Sender<ExportStep>>,
}

/// Première erreur d'un travail parallèle ; les suivantes n'en sont que des conséquences.
#[derive(Default)]
struct FirstError(Mutex<Option<String>>);

impl FirstError {
    fn record(&self, error: String) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert(error);
    }

    fn into_result(self) -> Result<(), String> {
        self.0.into_inner().unwrap_or_else(PoisonError::into_inner).map_or(Ok(()), Err)
    }
}

impl Export<'_> {
    fn say(&self, message: &str) {
        self.tell(ExportStep { message: message.into(), done: None });
    }

    fn tell(&self, step: ExportStep) {
        let _ = self.messages.lock().unwrap_or_else(PoisonError::into_inner).send(step);
    }

    fn run(&self) -> Result<NativeRenderOutcome, String> {
        let total_started = Instant::now();
        let composition = self.request.composition;
        let grid = FrameGrid::of(composition);
        let output_size = self.request.output_size.unwrap_or((composition.width, composition.height));
        if !output_size.0.is_multiple_of(2) || !output_size.1.is_multiple_of(2) {
            return Err("La taille de l’export doit être paire.".into());
        }
        self.say("Analyse des médias du montage…");
        let probe_started = Instant::now();
        let encoder = probe_best_h264_encoder(&self.runtime.ffmpeg);
        let facts = self.probe_assets()?;
        let probe_ms = elapsed_ms(probe_started);
        let opaque: HashSet<String> = composition
            .assets
            .iter()
            .filter(|asset| asset_is_opaque(asset, facts.get(&asset.asset_id)))
            .map(|asset| asset.asset_id.clone())
            .collect();
        let plan = compile_span_plan(composition, self.request.range_us, &opaque)?;
        let work = WorkDir::create()?;
        let cache = SpanCache::open(self.request.composition_root.join(SPAN_CACHE_DIR))?;
        let tasks = self.tasks(&plan, &encoder, output_size)?;
        let renderer =
            SpanRenderer::new(self.runtime, self.processes, &encoder, &facts, output_size, &work.0);

        let range = (grid.time_us(plan.spans[0].start_frame), {
            let last = plan.spans.last().map_or(0, |span| span.end_frame);
            grid.time_us(last)
        });
        let sources = self.audio_sources(range, &facts)?;
        let reused = AtomicU64::new(0);
        let ((files, spans_ms), ((audio, audio_key, loudness), audio_ms)) = std::thread::scope(|scope| {
            let sound = scope.spawn(|| {
                let audio_started = Instant::now();
                let made = self.audio(&sources, range, &cache, &work.0);
                let ms = elapsed_ms(audio_started);
                if made.is_err() {
                    self.processes.stop();
                }
                made.map(|out| (out, ms))
            });
            let spans_started = Instant::now();
            let images = self
                .render_spans(&tasks, &renderer, &cache, &work.0, &reused)
                .map(|out| (out, elapsed_ms(spans_started)));
            let sound = sound.join().unwrap_or_else(|_| Err("Le mixage s’est interrompu.".into()));
            // L'arrêt déclenché par une panne fait échouer l'autre travail avec « annulé ».
            match (images, sound) {
                (Ok(images), Ok(sound)) => Ok((images, sound)),
                (Err(error), Err(cause)) if error == CANCELLED => Err(cause),
                (Err(error), _) | (_, Err(error)) => Err(error),
            }
        })?;

        self.say("Assemblage du MP4 final…");
        let assemble_started = Instant::now();
        let partial = self.request.output.with_extension("partial.mp4");
        let assembled = assemble(&renderer, &plan, &files, &audio, &partial).and_then(|()| {
            std::fs::rename(&partial, self.request.output)
                .map_err(|error| format!("Publication du MP4 impossible : {error}"))
        });
        if let Err(error) = assembled {
            let _ = std::fs::remove_file(&partial);
            return Err(error);
        }
        let assemble_ms = elapsed_ms(assemble_started);
        if self.request.range_us.is_none() && self.request.output_size.is_none() {
            let keys = tasks.iter().map(|task| task.key.clone()).chain([audio_key]);
            cache.mark_active(&keys.collect::<BTreeSet<_>>())?;
        }
        let size_bytes = file_stamp(self.request.output)?.0;
        let count = |class| tasks.iter().filter(|task| task.span.class == class).count() as u32;
        Ok(NativeRenderOutcome {
            encoder: encoder.profile_label.to_owned(),
            hardware: encoder.hardware,
            width: output_size.0,
            height: output_size.1,
            frames: plan.total_frames,
            start_us: range.0,
            end_us: range.1,
            spans: SpanCounts {
                class_a: count(SpanClass::ClassA),
                class_b: count(SpanClass::ClassB),
                class_c: count(SpanClass::ClassC),
                reused: reused.load(Ordering::Acquire) as u32,
                edge_fallback: tasks
                    .iter()
                    .filter(|task| cache.details(&task.key)["painter"] == EDGE_PAINTER)
                    .count() as u32,
            },
            timings: ExportTimingsMs {
                total_ms: elapsed_ms(total_started),
                probe_ms,
                spans_ms,
                audio_ms,
                assemble_ms,
            },
            size_bytes,
            sha256: super::media::hash_file(self.request.output)?,
            loudness,
        })
    }

    /// Médias réellement posés sur la chronologie, analysés en parallèle.
    fn probe_assets(&self) -> Result<HashMap<String, MediaFacts>, String> {
        let composition = self.request.composition;
        let videos = composition.video_clips.iter().map(|clip| &clip.asset_id);
        let used: HashSet<&String> =
            videos.chain(composition.audio_clips.iter().map(|clip| &clip.asset_id)).collect();
        let wanted: Vec<&CompositionAsset> = composition
            .assets
            .iter()
            .filter(|asset| used.contains(&asset.asset_id) && needs_probe(asset.kind))
            .collect();
        let known = Mutex::new(HashMap::new());
        self.in_parallel(worker_count(), &wanted, |asset| {
            let facts = probe(&self.runtime.ffprobe, Path::new(&asset.path), self.processes)
                .map_err(|error| format!("« {} » : {error}", asset.name))?;
            known
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(asset.asset_id.clone(), facts);
            Ok(())
        })?;
        Ok(known.into_inner().unwrap_or_else(PoisonError::into_inner))
    }

    fn tasks(
        &self,
        plan: &SpanPlan,
        encoder: &H264EncoderProfile,
        output_size: (u32, u32),
    ) -> Result<Vec<SpanTask>, String> {
        let direct = format!(
            "{NATIVE_ENGINE_VERSION}|{}",
            encoder.output_args(plan.fps_num, plan.fps_den).join(" ")
        );
        let mut painted: Option<String> = None;
        let mut tasks = Vec::new();
        for span in &plan.spans {
            let mut task = SpanTask {
                span: span.clone(),
                reduced: span_composition(self.request.composition, span),
                key: String::new(),
            };
            let engine = if task.needs_page() {
                if painted.is_none() {
                    painted = Some(format!("{direct}|{}", self.runtime.stage_fingerprint()?));
                }
                painted.as_deref().unwrap_or(&direct)
            } else {
                &direct
            };
            task.key = span_signature(&task.reduced, span, output_size, engine)?;
            tasks.push(task);
        }
        Ok(tasks)
    }

    fn render_spans(
        &self,
        tasks: &[SpanTask],
        renderer: &SpanRenderer,
        cache: &SpanCache,
        work_dir: &Path,
        reused: &AtomicU64,
    ) -> Result<Vec<PathBuf>, String> {
        let files = Mutex::new(vec![PathBuf::new(); tasks.len()]);
        let total: u64 = tasks.iter().map(|task| u64::from(task.span.frames())).sum();
        let done = AtomicU64::new(0);
        let shown = AtomicU64::new(u64::MAX);
        let advanced = |frames: u32| {
            let done = done.fetch_add(u64::from(frames), Ordering::AcqRel) + u64::from(frames);
            let percent = done * 100 / total.max(1);
            if shown.swap(percent, Ordering::AcqRel) != percent {
                self.tell(ExportStep {
                    message: format!("Rendu des images : {} %", percent.min(100)),
                    done: Some(percent.min(100) as f32 / 100.0),
                });
            }
        };
        let stopped = || self.processes.is_stopped();
        let render = |index: usize, mut painter: Option<&mut ScenePainter>| -> Result<(), String> {
            let task = &tasks[index];
            let file = match cache.claim(&task.key, "mp4", &stopped)? {
                SpanSlot::Ready(path) => {
                    reused.fetch_add(1, Ordering::AcqRel);
                    advanced(task.span.frames());
                    path
                }
                SpanSlot::Reserved(slot) => {
                    let started = Instant::now();
                    renderer.render(task, painter.as_deref_mut(), slot.partial(), &advanced)?;
                    slot.commit(json!({
                        "engine": NATIVE_ENGINE_VERSION,
                        "class": format!("{:?}", task.span.class),
                        "frames": task.span.frames(),
                        "painter": painter.map(|painter| painter.name()),
                        "seconds": started.elapsed().as_secs_f32(),
                    }))?
                }
            };
            files.lock().unwrap_or_else(PoisonError::into_inner)[index] = file;
            Ok(())
        };

        let (painted, direct): (Vec<usize>, Vec<usize>) =
            (0..tasks.len()).partition(|index| tasks[*index].needs_page());
        let failure = FirstError::default();
        let next = [AtomicUsize::new(0), AtomicUsize::new(0)];
        std::thread::scope(|scope| {
            for worker in 0..scene_worker_count().min(painted.len()) {
                let (painted, next, render, failure) = (&painted, &next[0], &render, &failure);
                scope.spawn(move || {
                    let folder = work_dir.join(format!("scene-{worker}"));
                    let mut painter = ScenePainter::new(self.runtime, self.processes, folder);
                    while let Some(index) = painted.get(next.fetch_add(1, Ordering::AcqRel)) {
                        if let Err(error) = render(*index, Some(&mut painter)) {
                            failure.record(error);
                            self.processes.stop();
                            break;
                        }
                    }
                });
            }
            for _ in 0..worker_count().min(direct.len()) {
                let (direct, next, render, failure) = (&direct, &next[1], &render, &failure);
                scope.spawn(move || {
                    while let Some(index) = direct.get(next.fetch_add(1, Ordering::AcqRel)) {
                        if let Err(error) = render(*index, None) {
                            failure.record(error);
                            self.processes.stop();
                            break;
                        }
                    }
                });
            }
        });
        failure.into_result()?;
        Ok(files.into_inner().unwrap_or_else(PoisonError::into_inner))
    }

    fn audio_sources(
        &self,
        range: (i64, i64),
        facts: &HashMap<String, MediaFacts>,
    ) -> Result<Vec<AudioSource>, String> {
        if self.request.audio == AudioMode::Silent {
            return Ok(Vec::new());
        }
        let has_audio = |asset: &CompositionAsset| {
            Ok(facts.get(&asset.asset_id).is_some_and(|facts| facts.has_audio))
        };
        collect_sources(self.request.composition, range, &has_audio)
    }

    /// Rend la piste sonore, ou reprend celle d'un export précédent si rien ne l'a changée.
    fn audio(
        &self,
        sources: &[AudioSource],
        range: (i64, i64),
        cache: &SpanCache,
        work_dir: &Path,
    ) -> Result<(PathBuf, String, Option<(f64, f64)>), String> {
        let duration_us = range.1 - range.0;
        let mut hasher = Sha256::new();
        hasher.update(format!("{NATIVE_ENGINE_VERSION}|{:?}|{duration_us}|", self.request.audio));
        for source in sources {
            let (size, modified) = file_stamp(Path::new(&source.path))?;
            hasher.update(format!("{}|{size}|{modified}|", source.path));
        }
        if !sources.is_empty() {
            hasher.update(audio_master::mix_graph(sources, duration_us));
        }
        let key = format!("{:x}", hasher.finalize());
        let path = match cache.claim(&key, "m4a", &|| self.processes.is_stopped())? {
            SpanSlot::Ready(path) => path,
            SpanSlot::Reserved(slot) => {
                self.say("Mixage et mise à niveau du son…");
                let audio = AudioRenderer {
                    ffmpeg: &self.runtime.ffmpeg,
                    processes: self.processes,
                    work_dir,
                    duration_us,
                };
                let loudness = audio.render(sources, self.request.audio, slot.partial())?;
                slot.commit(json!({
                    "engine": NATIVE_ENGINE_VERSION,
                    "loudness": loudness.map(|Loudness { integrated, true_peak, .. }| [integrated, true_peak]),
                }))?
            }
        };
        let loudness = cache.details(&key)["loudness"]
            .as_array()
            .and_then(|pair| Some((pair.first()?.as_f64()?, pair.get(1)?.as_f64()?)));
        Ok((path, key, loudness))
    }

    fn in_parallel<T: Sync>(
        &self,
        workers: usize,
        items: &[T],
        work: impl Fn(&T) -> Result<(), String> + Sync,
    ) -> Result<(), String> {
        let failure = FirstError::default();
        let next = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..workers.min(items.len()) {
                scope.spawn(|| {
                    while let Some(item) = items.get(next.fetch_add(1, Ordering::AcqRel)) {
                        if let Err(error) = work(item) {
                            failure.record(error);
                            self.processes.stop();
                            break;
                        }
                    }
                });
            }
        });
        failure.into_result()
    }
}

fn logical_cores() -> usize {
    std::thread::available_parallelism().map_or(4, usize::from)
}

/// Encodages simultanés : FFmpeg est lui-même parallèle, deux à quatre suffisent.
fn worker_count() -> usize {
    (logical_cores() / 3).clamp(2, 4)
}

/// Une page de scène occupe plusieurs cœurs (page, carte graphique, encodeur).
fn scene_worker_count() -> usize {
    (logical_cores() / 4).clamp(1, 2)
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
