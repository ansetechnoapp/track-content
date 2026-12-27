//! Piste sonore complète de l'export, rendue d'un seul tenant pour qu'aucun raccord ne claque.
//!
//! Les niveaux viennent du mélangeur de l'aperçu ([`AudioMixPlan::clip_level`]) : enveloppes,
//! effacement sous la voix et bus sont échantillonnés, pas réécrits.
use super::super::composition::{AudioClipKind, Composition, CompositionAsset};
use super::super::native_playback::{AudioClipMix, AudioDuckingMix, AudioMixPlan};
use super::base_filters::seconds;
use super::process::ExportProcesses;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const TARGET_LUFS: f64 = -14.0;
const TARGET_PEAK_DBTP: f64 = -1.0;
const TARGET_RANGE_LU: f64 = 11.0;
/// Un graphe de plus de 32 entrées est coupé : FFmpeg ouvre toutes ses entrées à la fois.
const MAX_MIX_INPUTS: usize = 32;
const RAMP_STEPS: i64 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioMode {
    /// Export final : −14 LUFS, −1 dBTP.
    Master,
    /// Extrait ou plan précalculé : le mix tel quel, à l'abri de l'écrêtage.
    Direct,
    /// Images seules : la piste sonore est silencieuse.
    Silent,
}

/// Un clip sonore prêt à mixer ; ses temps sont relatifs à son propre début.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioSource {
    pub path: String,
    source_in_us: i64,
    duration_us: i64,
    /// Début dans la plage exportée ; négatif si la plage commence au milieu du clip.
    offset_us: i64,
    rate: f64,
    level: Vec<(i64, f64)>,
    fade_in_us: i64,
    fade_out_us: i64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loudness {
    pub integrated: f64,
    pub true_peak: f64,
    range: f64,
    threshold: f64,
    offset: f64,
}

fn plan(composition: &Composition) -> AudioMixPlan {
    let treatments = &composition.text_audio.audio;
    let track_muted = |track_id: &str| {
        composition.tracks.iter().any(|track| track.track_id == track_id && track.muted)
    };
    let any_solo = treatments.iter().any(|treatment| treatment.solo);
    let voices = composition
        .audio_clips
        .iter()
        .filter(|clip| !composition.clip_is_disabled(&clip.clip_id))
        .map(|clip| {
            let treatment = treatments.iter().find(|entry| entry.clip_id == clip.clip_id);
            let ducking = treatment.and_then(|treatment| treatment.ducking.as_ref());
            AudioClipMix {
                clip_id: clip.clip_id.clone(),
                kind: clip.kind,
                start_us: composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us),
                source_in_us: clip.source_in_us,
                duration_us: clip.duration_us,
                source_rate: 1.0,
                gain: clip.gain,
                fade_in_us: clip.fade_in_us,
                fade_out_us: clip.fade_out_us,
                muted: track_muted(&clip.track_id)
                    || treatment.is_some_and(|treatment| treatment.muted)
                    || (any_solo && !treatment.is_some_and(|treatment| treatment.solo)),
                samples: Vec::new(),
                envelope: treatment.map_or_else(Vec::new, |treatment| treatment.envelope.clone()),
                ducking: ducking.map(|ducking| AudioDuckingMix {
                    voice_clip_ids: ducking.voice_clip_ids.clone(),
                    target_gain: ducking.target_gain,
                    attack_us: ducking.attack_us,
                    release_us: ducking.release_us,
                }),
            }
        });
    let embedded = composition.video_clips.iter().map(|clip| AudioClipMix {
        clip_id: clip.clip_id.clone(),
        kind: AudioClipKind::Effect,
        start_us: clip.start_us,
        source_in_us: clip.source_in_us,
        duration_us: clip.duration_us,
        source_rate: composition.video_playback_rate(&clip.clip_id).clamp(0.25, 4.0),
        gain: 1.0,
        fade_in_us: 0,
        fade_out_us: 0,
        muted: track_muted(&clip.track_id)
            || composition.source_audio_is_muted(&clip.clip_id)
            || composition.clip_is_disabled(&clip.clip_id),
        samples: Vec::new(),
        envelope: Vec::new(),
        ducking: None,
    });
    AudioMixPlan {
        clips: voices.chain(embedded).collect(),
        buses: composition.text_audio.buses,
        ..AudioMixPlan::default()
    }
}

/// Courbe de niveau d'un clip, réduite aux points utiles entre lesquels elle est droite.
fn level_curve(plan: &AudioMixPlan, clip: &AudioClipMix) -> Vec<(i64, f64)> {
    let mut times = vec![0, clip.duration_us];
    times.extend(clip.envelope.iter().map(|point| point.time_us - clip.start_us));
    if let Some(ducking) = &clip.ducking {
        for voice in plan.clips.iter().filter(|voice| voice.kind == AudioClipKind::Voiceover) {
            let start = voice.start_us - clip.start_us;
            let end = start + voice.duration_us;
            let ramps = [(start, -ducking.attack_us.max(0)), (end, ducking.release_us.max(0))];
            for (edge, length) in ramps {
                times.extend([edge - 1, edge]);
                times.extend((1..=RAMP_STEPS).map(|step| edge + length * step / RAMP_STEPS));
            }
        }
    }
    times.retain(|time| (0..=clip.duration_us).contains(time));
    times.sort_unstable();
    times.dedup();
    let mut points: Vec<(i64, f64)> = Vec::new();
    for time in times {
        let level = f64::from(plan.clip_level(clip, clip.start_us + time) * plan.buses.master);
        if let [.., before, middle] = points[..] {
            let expected = before.1
                + (level - before.1) * (middle.0 - before.0) as f64 / (time - before.0) as f64;
            if (expected - middle.1).abs() < 1e-5 {
                points.pop();
            }
        }
        points.push((time, level));
    }
    points
}

/// Clips audibles dans la plage. `has_audio` dit si FFmpeg trouve une piste sonore dans un média.
pub fn collect_sources(
    composition: &Composition,
    (range_start, range_end): (i64, i64),
    has_audio: &dyn Fn(&CompositionAsset) -> Result<bool, String>,
) -> Result<Vec<AudioSource>, String> {
    let plan = plan(composition);
    let audio_assets = composition.audio_clips.iter().map(|clip| (&clip.clip_id, &clip.asset_id));
    let video_assets = composition.video_clips.iter().map(|clip| (&clip.clip_id, &clip.asset_id));
    let assets: Vec<_> = audio_assets.chain(video_assets).collect();
    let mut sources = Vec::new();
    for clip in &plan.clips {
        let end = clip.start_us.saturating_add(clip.duration_us);
        if clip.muted || clip.duration_us <= 0 || end <= range_start || clip.start_us >= range_end {
            continue;
        }
        let asset = assets
            .iter()
            .find(|(clip_id, _)| **clip_id == clip.clip_id)
            .and_then(|(_, asset_id)| composition.asset(asset_id));
        let Some(asset) = asset else { continue };
        if !has_audio(asset)? {
            if composition.video_clips.iter().any(|video| video.clip_id == clip.clip_id) {
                continue;
            }
            return Err(format!("« {} » ne contient plus de son décodable.", asset.name));
        }
        let level = level_curve(&plan, clip);
        if level.iter().all(|(_, gain)| *gain <= 0.0) {
            continue;
        }
        sources.push(AudioSource {
            path: asset.path.clone(),
            source_in_us: clip.source_in_us,
            duration_us: clip.duration_us,
            offset_us: clip.start_us - range_start,
            rate: clip.source_rate,
            level,
            fade_in_us: clip.fade_in_us,
            fade_out_us: clip.fade_out_us,
        });
    }
    Ok(sources)
}

/// Expression FFmpeg d'une courbe, en arbre équilibré : cent voix ne font que sept niveaux.
fn level_expression(points: &[(i64, f64)]) -> String {
    match points {
        [] => "1".into(),
        [(_, level)] => format!("{level:.6}"),
        [(from, low), (to, high)] => {
            let slope = (high - low) / ((to - from).max(1) as f64 / 1_000_000.0);
            format!("{low:.6}+({slope:.6})*(t-{})", seconds(*from))
        }
        _ => {
            let middle = points.len() / 2;
            format!(
                "if(lt(t,{}),{},{})",
                seconds(points[middle].0),
                level_expression(&points[..=middle]),
                level_expression(&points[middle..])
            )
        }
    }
}

/// `atempo` garde sa qualité entre 0,5× et 2× : les vitesses extrêmes passent par deux étages.
fn tempo_chain(rate: f64) -> Vec<String> {
    let mut chain = Vec::new();
    let mut rest = rate;
    while rest > 2.0 {
        chain.push("atempo=2".into());
        rest /= 2.0;
    }
    while rest < 0.5 {
        chain.push("atempo=0.5".into());
        rest *= 2.0;
    }
    if (rest - 1.0).abs() > 1e-6 {
        chain.push(format!("atempo={rest:.6}"));
    }
    chain
}

fn source_chain(source: &AudioSource) -> String {
    let consumed = (source.duration_us as f64 * source.rate).ceil() as i64;
    let mut chain = vec![
        format!("atrim=start={}:duration={}", seconds(source.source_in_us), seconds(consumed)),
        "asetpts=PTS-STARTPTS".into(),
        "aresample=48000".into(),
        "aformat=sample_fmts=fltp:channel_layouts=stereo".into(),
    ];
    chain.extend(tempo_chain(source.rate));
    let steady = source.level.iter().all(|(_, gain)| (gain - source.level[0].1).abs() < 1e-6);
    if steady {
        chain.push(format!("volume={:.6}", source.level[0].1));
    } else {
        // Le niveau est relu toutes les 256 valeurs, soit 5 ms : aucune marche audible.
        chain.push("asetnsamples=n=256:p=0".into());
        chain.push(format!("volume='{}':eval=frame", level_expression(&source.level)));
    }
    if source.fade_in_us > 0 {
        chain.push(format!("afade=t=in:st=0:d={}", seconds(source.fade_in_us)));
    }
    if source.fade_out_us > 0 {
        let start = (source.duration_us - source.fade_out_us).max(0);
        chain.push(format!("afade=t=out:st={}:d={}", seconds(start), seconds(source.fade_out_us)));
    }
    chain.push(format!("atrim=duration={}", seconds(source.duration_us)));
    if source.offset_us < 0 {
        chain.push(format!("atrim=start={}", seconds(-source.offset_us)));
        chain.push("asetpts=PTS-STARTPTS".into());
    } else {
        let samples = (source.offset_us as f64 * 0.048).round() as i64;
        chain.push(format!("adelay={samples}S:all=1"));
    }
    chain.join(",")
}

/// Graphe de mixage : une chaîne par clip, puis une somme sans renormalisation.
pub fn mix_graph(sources: &[AudioSource], duration_us: i64) -> String {
    let chains = sources.iter().enumerate();
    let mut graph: Vec<String> =
        chains.map(|(index, source)| format!("[{index}:a:0]{}[a{index}]", source_chain(source))).collect();
    let labels: String = (0..sources.len()).map(|index| format!("[a{index}]")).collect();
    graph.push(format!(
        "{labels}amix=inputs={}:duration=longest:dropout_transition=0:normalize=0,{}[mix]",
        sources.len(),
        padded(duration_us)
    ));
    graph.join(";\n")
}

fn padded(duration_us: i64) -> String {
    // Un silence sans fin suivi de `atrim` fige parfois FFmpeg (13 mixages sur 80 en charge).
    let duration = seconds(duration_us);
    format!("apad=whole_dur={duration},atrim=duration={duration}")
}

pub struct AudioRenderer<'a> {
    pub ffmpeg: &'a Path,
    pub processes: &'a ExportProcesses,
    pub work_dir: &'a Path,
    pub duration_us: i64,
}

impl AudioRenderer<'_> {
    fn ffmpeg(&self) -> Command {
        let mut command = crate::system_command::background_command(self.ffmpeg);
        command.args(["-hide_banner", "-nostdin", "-nostats", "-y", "-loglevel", "error"]);
        command
    }

    /// Rend la piste complète dans `output` (AAC) ; la sonie mesurée accompagne un export maître.
    pub fn render(
        &self,
        sources: &[AudioSource],
        mode: AudioMode,
        output: &Path,
    ) -> Result<Option<Loudness>, String> {
        if sources.is_empty() {
            let mut command = self.ffmpeg();
            command.args(["-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo"]);
            command.args(["-t", &seconds(self.duration_us)]);
            self.encode(command, output)?;
            return Ok(None);
        }
        let mix = self.mix(sources)?;
        if mode != AudioMode::Master {
            self.filter_to_aac(&mix, "alimiter=limit=0.95:level=false", output)?;
            return Ok(None);
        }
        self.normalize(&mix, output)
    }

    fn mix(&self, sources: &[AudioSource]) -> Result<PathBuf, String> {
        let mut parts = Vec::new();
        for (index, group) in sources.chunks(MAX_MIX_INPUTS).enumerate() {
            let part = self.work_dir.join(format!("mix-{index}.wav"));
            let inputs: Vec<&str> = group.iter().map(|source| source.path.as_str()).collect();
            self.mix_files(&inputs, &mix_graph(group, self.duration_us), &part)?;
            parts.push(part);
        }
        while parts.len() > 1 {
            let mut merged = Vec::new();
            for (index, group) in parts.chunks(MAX_MIX_INPUTS).enumerate() {
                let part = self.work_dir.join(format!("mix-{}-{index}.wav", parts.len()));
                let inputs: Vec<_> = group.iter().map(|path| path.to_string_lossy()).collect();
                let inputs: Vec<&str> = inputs.iter().map(AsRef::as_ref).collect();
                let labels: String = (0..group.len()).map(|index| format!("[{index}:a:0]")).collect();
                let graph = format!(
                    "{labels}amix=inputs={}:duration=longest:dropout_transition=0:normalize=0,{}[mix]",
                    group.len(),
                    padded(self.duration_us)
                );
                self.mix_files(&inputs, &graph, &part)?;
                for used in group {
                    let _ = std::fs::remove_file(used);
                }
                merged.push(part);
            }
            parts = merged;
        }
        parts.pop().ok_or_else(|| "Le mixage n’a rien produit.".into())
    }

    fn mix_files(&self, inputs: &[&str], graph: &str, output: &Path) -> Result<(), String> {
        // Un graphe long dépasserait la ligne de commande Windows : FFmpeg le lit dans un fichier.
        let script = output.with_extension("graph.txt");
        std::fs::write(&script, graph)
            .map_err(|error| format!("Graphe de mixage impossible à écrire : {error}"))?;
        let mut command = self.ffmpeg();
        for input in inputs {
            command.args(["-i", input]);
        }
        command.arg("-/filter_complex").arg(&script).args(["-map", "[mix]"]);
        self.to_float_wav(command, output)
    }

    fn to_float_wav(&self, mut command: Command, output: &Path) -> Result<(), String> {
        command.args(["-c:a", "pcm_f32le", "-ar", "48000", "-rf64", "auto"]).arg(output);
        self.processes.run(&mut command, "Mixage audio").map(|_| ())
    }

    fn encode(&self, mut command: Command, output: &Path) -> Result<(), String> {
        command.args(["-vn", "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2"]).arg(output);
        self.processes.run(&mut command, "Encodage audio").map(|_| ())
    }

    fn filter_to_aac(&self, input: &Path, filter: &str, output: &Path) -> Result<(), String> {
        let mut command = self.ffmpeg();
        command.arg("-i").arg(input).args(["-af", &format!("{filter},aresample=48000")]);
        self.encode(command, output)
    }

    fn measure(&self, input: &Path) -> Result<Loudness, String> {
        let mut command = self.ffmpeg();
        let filter = format!(
            "loudnorm=I={TARGET_LUFS}:TP={TARGET_PEAK_DBTP}:LRA={TARGET_RANGE_LU}:print_format=json"
        );
        command.args(["-loglevel", "info", "-i"]).arg(input);
        command.args(["-map", "0:a:0", "-af", &filter, "-f", "null", "-"]);
        parse_loudness(&self.processes.run(&mut command, "Mesure de la sonie")?.stderr)
    }

    /// Deux passes : mesure du mix, puis gain linéaire. Un limiteur transparent n'intervient que
    /// si des crêtes empêchent d'atteindre −14 LUFS ; le fichier AAC final est toujours remesuré.
    fn normalize(&self, mix: &Path, output: &Path) -> Result<Option<Loudness>, String> {
        let original = self.measure(mix)?;
        if !original.integrated.is_finite() || original.integrated <= -70.0 {
            self.filter_to_aac(mix, "anull", output)?;
            return Ok(None);
        }
        let limited = self.work_dir.join("mix-limite.wav");
        let mut ceiling = TARGET_PEAK_DBTP;
        let mut last = original;
        for _ in 0..3 {
            let mut gain = TARGET_LUFS - original.integrated;
            let mut source = (mix, original);
            if original.true_peak + gain > ceiling {
                // Le limiteur retire un peu de sonie : un second tour la compense.
                for _ in 0..2 {
                    let peak = 10f64.powf((ceiling - 0.5) / 20.0);
                    let mut command = self.ffmpeg();
                    command.arg("-i").arg(mix).args([
                        "-af",
                        &format!(
                            "volume={gain:.3}dB,aresample=192000,\
                             alimiter=limit={peak:.6}:attack=5:release=80:level=false:latency=true"
                        ),
                    ]);
                    self.to_float_wav(command, &limited)?;
                    source = (&limited, self.measure(&limited)?);
                    let missing = TARGET_LUFS - source.1.integrated;
                    if missing.abs() < 0.2 {
                        break;
                    }
                    gain += missing;
                }
            }
            self.filter_to_aac(source.0, &second_pass(&source.1, ceiling), output)?;
            last = self.measure(output)?;
            if (last.integrated - TARGET_LUFS).abs() <= 0.5 && last.true_peak <= TARGET_PEAK_DBTP {
                break;
            }
            ceiling -= (last.true_peak - TARGET_PEAK_DBTP + 0.1).max(0.3);
        }
        Ok(Some(last))
    }
}

/// Seconde passe linéaire. `loudnorm` bascule en mode dynamique si une condition manque : dans ces
/// cas, un gain fixe donne exactement le même niveau sans pompage.
fn second_pass(measured: &Loudness, ceiling: f64) -> String {
    let gain = TARGET_LUFS - measured.integrated;
    if measured.range <= 0.0 || measured.true_peak + gain > TARGET_PEAK_DBTP {
        let safe = gain.min(ceiling - measured.true_peak);
        return format!("volume={safe:.3}dB");
    }
    let range = TARGET_RANGE_LU.max(measured.range.ceil()).min(50.0);
    format!(
        "loudnorm=I={TARGET_LUFS}:TP={TARGET_PEAK_DBTP}:LRA={range}:measured_I={}:measured_TP={}:\
         measured_LRA={}:measured_thresh={}:offset={}:linear=true",
        measured.integrated, measured.true_peak, measured.range, measured.threshold, measured.offset
    )
}

fn parse_loudness(stderr: &str) -> Result<Loudness, String> {
    let unreadable = || "La mesure de sonie de FFmpeg est illisible.".to_owned();
    let start = stderr.rfind("\n{").ok_or_else(unreadable)?;
    let end = stderr[start..].find('}').ok_or_else(unreadable)? + start;
    let report: Value = serde_json::from_str(&stderr[start..=end]).map_err(|_| unreadable())?;
    let number = |name: &str| {
        report[name].as_str().and_then(|text| text.trim().parse::<f64>().ok()).ok_or_else(unreadable)
    };
    Ok(Loudness {
        integrated: number("input_i")?,
        true_peak: number("input_tp")?,
        range: number("input_lra")?,
        threshold: number("input_thresh")?,
        offset: number("target_offset")?,
    })
}

#[cfg(test)]
#[path = "audio_master_tests.rs"]
mod tests;
