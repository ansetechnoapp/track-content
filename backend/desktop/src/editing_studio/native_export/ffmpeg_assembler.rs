//! Rend chaque segment avec l'encodeur commun, puis les assemble sans réencodage.
use super::base_filters::{BaseInput, RGB_TO_MASTER, color_input, media_input};
use super::color_lut::generate_cube_lut_33;
use super::encoder_probe::{COLOR_ARGS, H264EncoderProfile, track_timescale};
use super::media_facts::{MediaFacts, probe};
use super::osr_composite::ScenePainter;
use super::osr_pipe::{FrameLayout, FrameSpec};
use super::process::ExportProcesses;
use super::span_compiler::{ExportSpan, FrameGrid, SpanBase, SpanClass, SpanPlan};
use super::span_job::page_job;
use super::super::composition::{Composition, CompositionAssetKind};
use super::ExportRuntime;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// Segment prêt à rendre : ce qu'il montre et sa clé de cache.
pub struct SpanTask {
    pub span: ExportSpan,
    pub reduced: Composition,
    pub key: String,
}

impl SpanTask {
    /// Vrai si la page doit peindre quelque chose pour ce segment.
    pub fn needs_page(&self) -> bool {
        self.span.has_overlay || self.span.base == SpanBase::Scene
    }
}

pub struct SpanRenderer<'a> {
    pub runtime: &'a ExportRuntime,
    pub processes: &'a ExportProcesses,
    pub encoder: &'a H264EncoderProfile,
    pub facts: &'a HashMap<String, MediaFacts>,
    pub output_size: (u32, u32),
    pub work_dir: &'a Path,
    master_header: OnceLock<Option<String>>,
}

impl<'a> SpanRenderer<'a> {
    pub fn new(
        runtime: &'a ExportRuntime,
        processes: &'a ExportProcesses,
        encoder: &'a H264EncoderProfile,
        facts: &'a HashMap<String, MediaFacts>,
        output_size: (u32, u32),
        work_dir: &'a Path,
    ) -> Self {
        Self {
            runtime,
            processes,
            encoder,
            facts,
            output_size,
            work_dir,
            master_header: OnceLock::new(),
        }
    }

    fn ffmpeg(&self) -> Command {
        let mut command = crate::system_command::background_command(&self.runtime.ffmpeg);
        command.args(["-hide_banner", "-nostats", "-y", "-loglevel", "error"]);
        command
    }

    /// Rend un segment dans `output` et vérifie son nombre exact d'images.
    pub fn render(
        &self,
        task: &SpanTask,
        painter: Option<&mut ScenePainter>,
        output: &Path,
        advanced: &dyn Fn(u32),
    ) -> Result<(), String> {
        match (task.needs_page(), painter) {
            (true, Some(painter)) if task.span.base == SpanBase::Scene => {
                self.render_scene(task, painter, output, advanced)?;
            }
            (true, Some(painter)) => self.render_layered(task, painter, output, advanced)?,
            (true, None) => return Err("Ce segment demande le moteur de scène.".into()),
            (false, _) => {
                self.render_direct(task, output)?;
                advanced(task.span.frames());
            }
        }
        let rendered = probe(&self.runtime.ffprobe, output, self.processes)?;
        let expected = (self.output_size, task.span.frames());
        if ((rendered.width, rendered.height), rendered.frames) != expected {
            return Err(format!(
                "Un segment contient {} images {}×{} au lieu de {} images {}×{}.",
                rendered.frames,
                rendered.width,
                rendered.height,
                expected.1,
                expected.0.0,
                expected.0.1
            ));
        }
        Ok(())
    }

    fn finish_command(&self, command: &mut Command, span: &ExportSpan, grid: FrameGrid, output: &Path) {
        command
            .args(["-map", "[image]", "-an", "-frames:v", &span.frames().to_string()])
            .args(self.encoder.output_args(grid.fps_num, grid.fps_den))
            .args(["-f", "mp4"])
            .arg(output);
    }

    /// Entrée `rawvideo` alimentée par la page.
    fn pipe_input(&self, command: &mut Command, layout: FrameLayout, grid: FrameGrid) {
        let (width, height) = self.output_size;
        command.args(["-f", "rawvideo", "-pix_fmt", layout.pixel_format()]);
        if layout == FrameLayout::Overlay {
            command.args(COLOR_ARGS);
        }
        command
            .args(["-s", &format!("{width}x{height}")])
            .args(["-r", &format!("{}/{}", grid.fps_num, grid.fps_den)])
            .args(["-i", "pipe:0"]);
    }

    fn base(&self, task: &SpanTask) -> Result<BaseInput, String> {
        let grid = FrameGrid::of(&task.reduced);
        let SpanBase::Media { clip_id, steps, .. } = &task.span.base else {
            return Ok(color_input(self.output_size, grid, task.span.frames()));
        };
        let videos = task.reduced.video_clips.iter().map(|clip| (&clip.clip_id, &clip.asset_id));
        let images = task.reduced.image_clips.iter().map(|clip| (&clip.clip_id, &clip.asset_id));
        let asset = videos
            .chain(images)
            .find(|(id, _)| *id == clip_id)
            .and_then(|(_, asset_id)| task.reduced.asset(asset_id))
            .ok_or("Le média d’un segment est introuvable.")?;
        let lut = if steps.is_empty() {
            None
        } else {
            let path = self.work_dir.join(format!("{}.cube", task.key));
            std::fs::write(&path, generate_cube_lut_33(steps))
                .map_err(|error| format!("LUT d’un plan impossible à écrire : {error}"))?;
            Some(path)
        };
        let facts = self.facts.get(&asset.asset_id).cloned().unwrap_or_default();
        media_input(&task.reduced, asset, &facts, &task.span, self.output_size, lut.as_deref())
    }

    fn render_direct(&self, task: &SpanTask, output: &Path) -> Result<(), String> {
        if self.copy_stream(task, output)? {
            return Ok(());
        }
        let base = self.base(task)?;
        let mut command = self.ffmpeg();
        command.arg("-nostdin").args(&base.args);
        command.args(["-filter_complex", &format!("{};[base]null[image]", base.graph)]);
        self.finish_command(&mut command, &task.span, FrameGrid::of(&task.reduced), output);
        self.processes.run(&mut command, "Encodage d’un segment").map(|_| ())
    }

    fn render_layered(
        &self,
        task: &SpanTask,
        painter: &mut ScenePainter,
        output: &Path,
        advanced: &dyn Fn(u32),
    ) -> Result<(), String> {
        let grid = FrameGrid::of(&task.reduced);
        let base = self.base(task)?;
        let job = page_job(&task.reduced, &task.span, self.output_size, &BTreeMap::new())?;
        let spec = FrameSpec {
            size: self.output_size,
            frames: task.span.frames(),
            layout: FrameLayout::Overlay,
        };
        let encoder = || {
            let mut command = self.ffmpeg();
            command.args(&base.args);
            self.pipe_input(&mut command, FrameLayout::Overlay, grid);
            let graph = format!(
                "{};[1:v]setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv,\
                 setsar=1[calque];[base][calque]overlay=format=yuv420:alpha=straight[image]",
                base.graph
            );
            command.args(["-filter_complex", &graph]);
            self.finish_command(&mut command, &task.span, grid, output);
            command
        };
        painter.paint(&job, spec, &encoder, advanced).map(|_| ())
    }

    fn render_scene(
        &self,
        task: &SpanTask,
        painter: &mut ScenePainter,
        output: &Path,
        advanced: &dyn Fn(u32),
    ) -> Result<(), String> {
        let grid = FrameGrid::of(&task.reduced);
        let frames = painter.extract_videos(&task.reduced, &task.span, self.output_size, self.facts)?;
        let job = page_job(&task.reduced, &task.span, self.output_size, &frames)?;
        let spec = FrameSpec {
            size: self.output_size,
            frames: task.span.frames(),
            layout: FrameLayout::Opaque,
        };
        let encoder = || {
            let mut command = self.ffmpeg();
            self.pipe_input(&mut command, FrameLayout::Opaque, grid);
            command.args(["-filter_complex", &format!("[0:v]{RGB_TO_MASTER}[image]")]);
            self.finish_command(&mut command, &task.span, grid, output);
            command
        };
        let painted = painter.paint(&job, spec, &encoder, advanced);
        painter.discard_videos(&task.reduced);
        painted.map(|_| ())
    }

    /// Recopie un fichier déjà au profil maître (une scène vivante cuite, par exemple). Au moindre
    /// doute, rend `false` : le segment est alors encodé normalement.
    fn copy_stream(&self, task: &SpanTask, output: &Path) -> Result<bool, String> {
        let SpanBase::Media { clip_id, .. } = &task.span.base else {
            return Ok(false);
        };
        let grid = FrameGrid::of(&task.reduced);
        let Some(clip) = task.reduced.video_clips.iter().find(|clip| clip.clip_id == *clip_id) else {
            return Ok(false);
        };
        let whole_clip = task.span.class == SpanClass::ClassA
            && clip.source_in_us == 0
            && grid.first_frame_at(clip.start_us) == task.span.start_frame
            && (task.reduced.video_playback_rate(clip_id) - 1.0).abs() < 1e-9;
        let (Some(asset), Some(facts)) =
            (task.reduced.asset(&clip.asset_id), self.facts.get(&clip.asset_id))
        else {
            return Ok(false);
        };
        if !whole_clip || !self.is_master_like(facts, grid, task.span.frames()) {
            return Ok(false);
        }
        let mut command = self.ffmpeg();
        command
            .args(["-nostdin", "-i", &asset.path, "-map", "0:v:0", "-c:v", "copy", "-an"])
            .args(["-video_track_timescale", &track_timescale(grid.fps_num).to_string()])
            .args(["-f", "mp4"])
            .arg(output);
        if self.processes.run(&mut command, "Copie d’un segment").is_err() {
            return if self.processes.is_stopped() {
                Err(super::process::CANCELLED.into())
            } else {
                Ok(false)
            };
        }
        let copied = probe(&self.runtime.ffprobe, output, self.processes)?;
        Ok(copied.frames == task.span.frames())
    }

    fn is_master_like(&self, facts: &MediaFacts, grid: FrameGrid, frames: u32) -> bool {
        let matches = facts.codec == "h264"
            && (facts.width, facts.height) == self.output_size
            && facts.pix_fmt == "yuv420p"
            && facts.color_space == "bt709"
            && facts.color_range == "tv"
            && !facts.b_frames
            && facts.frames == frames
            && facts.fps == format!("{}/{}", grid.fps_num, grid.fps_den);
        // L'en-tête H.264 doit être identique au bit près : le MP4 final n'en porte qu'un.
        matches
            && !facts.extradata_hash.is_empty()
            && self.master_header(grid).is_some_and(|header| header == facts.extradata_hash)
    }

    /// En-tête H.264 que l'encodeur maître écrit à cette taille et à cette cadence.
    fn master_header(&self, grid: FrameGrid) -> Option<&str> {
        self.master_header
            .get_or_init(|| {
                let path = self.work_dir.join("reference.mp4");
                let base = color_input(self.output_size, grid, 2);
                let mut command = self.ffmpeg();
                command.arg("-nostdin").args(&base.args);
                command
                    .args(["-filter_complex", &base.graph, "-map", "[base]", "-frames:v", "2"])
                    .args(self.encoder.output_args(grid.fps_num, grid.fps_den))
                    .args(["-f", "mp4"])
                    .arg(&path);
                self.processes.run(&mut command, "Référence d’encodage").ok()?;
                Some(probe(&self.runtime.ffprobe, &path, self.processes).ok()?.extradata_hash)
            })
            .as_deref()
    }
}

/// Liste `concat`. Chaque durée est recalculée depuis la grille : aucun arrondi ne s'accumule.
fn concat_list(files: &[PathBuf], plan: &SpanPlan) -> String {
    let grid = FrameGrid {
        fps_num: plan.fps_num,
        fps_den: plan.fps_den,
    };
    let first = plan.spans.first().map_or(0, |span| span.start_frame);
    let mut list = String::from("ffconcat version 1.0\n");
    for (file, span) in files.iter().zip(&plan.spans) {
        let path = crate::runtime_paths::external_process_path(file);
        let path = path.to_string_lossy().replace('\\', "/").replace('\'', r"'\''");
        let elapsed = |frame: u32| (grid.seconds(frame - first) * 1_000_000.0).round() as i64;
        let duration = elapsed(span.end_frame) - elapsed(span.start_frame);
        list.push_str(&format!(
            "file '{path}'\nduration {}\n",
            super::base_filters::seconds(duration)
        ));
    }
    list
}

/// Assemble les segments et la piste sonore par simple copie, puis vérifie le fichier obtenu.
pub fn assemble(
    renderer: &SpanRenderer,
    plan: &SpanPlan,
    files: &[PathBuf],
    audio: &Path,
    output: &Path,
) -> Result<(), String> {
    let list = renderer.work_dir.join("spans.txt");
    std::fs::write(&list, concat_list(files, plan))
        .map_err(|error| format!("Liste d’assemblage impossible à écrire : {error}"))?;
    let mut command = renderer.ffmpeg();
    command
        .args(["-nostdin", "-f", "concat", "-safe", "0", "-i"])
        .arg(&list)
        .arg("-i")
        .arg(audio)
        .args(["-map", "0:v:0", "-map", "1:a:0", "-c:v", "copy", "-c:a", "copy"])
        .args(["-video_track_timescale", &track_timescale(plan.fps_num).to_string()])
        .args(["-movflags", "+faststart", "-f", "mp4"])
        .arg(output);
    renderer.processes.run(&mut command, "Assemblage du MP4")?;
    let result = probe(&renderer.runtime.ffprobe, output, renderer.processes)?;
    if result.codec != "h264"
        || (result.width, result.height) != renderer.output_size
        || result.frames != plan.total_frames
        || !result.has_audio
    {
        return Err(format!(
            "Le MP4 assemblé est incomplet : {} {}×{}, {} images sur {}, son {}.",
            result.codec,
            result.width,
            result.height,
            result.frames,
            plan.total_frames,
            if result.has_audio { "présent" } else { "absent" }
        ));
    }
    Ok(())
}

/// Médias dont FFmpeg doit connaître les caractéristiques : tout sauf les images.
pub fn needs_probe(kind: CompositionAssetKind) -> bool {
    kind != CompositionAssetKind::Image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concat_durations_add_up_to_the_exact_timeline() {
        let span = |start_frame, end_frame| ExportSpan {
            class: SpanClass::ClassB,
            base: SpanBase::Color,
            start_frame,
            end_frame,
            has_overlay: false,
            hidden: Default::default(),
        };
        let plan = SpanPlan {
            spans: vec![span(10, 11), span(11, 13), span(13, 100)],
            width: 1920,
            height: 1080,
            fps_num: 30_000,
            fps_den: 1001,
            total_frames: 90,
        };
        let files = ["a.mp4", "l'été.mp4", "c.mp4"].map(PathBuf::from);
        let list = concat_list(&files, &plan);
        assert!(list.starts_with("ffconcat version 1.0\nfile 'a.mp4'\nduration 0.033367\n"));
        assert!(list.contains(r"file 'l'\''été.mp4'"));
        let total: f64 = list
            .lines()
            .filter_map(|line| line.strip_prefix("duration "))
            .map(|value| value.parse::<f64>().unwrap())
            .sum();
        assert!((total - 90.0 * 1001.0 / 30_000.0).abs() < 1e-6);
    }
}
