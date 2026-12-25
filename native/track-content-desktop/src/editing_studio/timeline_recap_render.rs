//! Style layouts, sound design and baking of the native timeline teaser.
//!
//! A teaser is compiled into a detached `Composition` that only exists to be baked: it
//! carries one image clip per rush, the keyframes of the chosen style, and the sound
//! effects synthesised for it. The native export engine then produces the MP4 that is
//! inserted on the real timeline.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use serde::{Deserialize, Serialize};

use super::composition::inspect_composition_asset_media;
use super::composition_bake::{BakeJob, BakeVocabulary};
use super::native_export::AudioMode;
use super::{
    AnimationProperty, AudioClip, AudioClipKind, Composition, CompositionAsset,
    CompositionAssetKind, CompositionKeyframe, CompositionRenderEngine, CompositionTrack,
    ImageClip, KeyframeInterpolation, MediaFitMode, RecapFrame, RecapStyle, RecapWorkspace,
    TimelineRecapConfig, animation,
};

/// Re-run the bake when the layout maths or the audio recipes change.
const RECAP_RENDER_VERSION: &str = "track-content-recap-render-v1";
const RECAP_CACHE_DIR: &str = "teaser";

static RECAP_VOCABULARY: BakeVocabulary = BakeVocabulary {
    noun: "teaser",
    store: "teaser",
    audio: AudioMode::Direct,
};

/// Alternating punch-in of the Flash Zapping style, in scale units.
const FLASH_PUNCH_SCALE: f64 = 1.06;
/// Cells of the filmstrip visible at the same time.
const FILMSTRIP_VISIBLE_CELLS: usize = 3;
/// Margin left between mosaic cells, in scale units.
const MOSAIC_GAP: f64 = 0.94;
/// Share of the mosaic played before the centre cell takes over the frame.
const MOSAIC_ZOOM_AT: f64 = 0.65;
/// Card scale of the investigation style, in canvas height units.
const CARD_SCALE: f64 = 0.58;
/// Sample rate of the synthesised effects.
const SFX_SAMPLE_RATE: u32 = 48_000;

/// One animated waypoint of a cell, measured from the beginning of its own clip.
#[derive(Clone, Debug, PartialEq)]
pub struct RecapMotionKey {
    pub offset_us: i64,
    pub offset_x: f64,
    pub offset_y: f64,
    pub scale: f64,
    pub opacity: f64,
    pub easing: KeyframeInterpolation,
}

/// A rush of the teaser placed in the layout: when it plays, where, and how it moves.
///
/// Offsets are measured from the centre of the canvas because that is where the renderer
/// anchors a visual clip, and scales are relative to the full canvas, which every clip
/// covers before being scaled.
#[derive(Clone, Debug, PartialEq)]
pub struct RecapCell {
    pub shot_index: usize,
    pub start_us: i64,
    pub duration_us: i64,
    pub track_index: usize,
    pub rotation_degrees: f64,
    pub keys: Vec<RecapMotionKey>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecapSfx {
    /// Airy sweep under a hard cut.
    Woosh,
    /// Mechanical frame advance of the filmstrip.
    Shutter,
    /// Graphic percussion of the mosaic.
    Bleep,
    /// Felted impact of an investigation card.
    Thud,
    /// Rising swell under the closing flash.
    Flash,
}

impl RecapSfx {
    #[allow(dead_code)]
    const ALL: [Self; 5] = [
        Self::Woosh,
        Self::Shutter,
        Self::Bleep,
        Self::Thud,
        Self::Flash,
    ];

    pub fn file_name(self) -> &'static str {
        match self {
            Self::Woosh => "recap-woosh.wav",
            Self::Shutter => "recap-shutter.wav",
            Self::Bleep => "recap-bleep.wav",
            Self::Thud => "recap-thud.wav",
            Self::Flash => "recap-flash.wav",
        }
    }

    /// lavfi source and post-processing of the effect. FFmpeg renders them locally, so the
    /// styles keep their sound design without importing a sound bank.
    fn lavfi(self) -> (&'static str, &'static str) {
        match self {
            Self::Woosh => (
                "anoisesrc=color=pink:amplitude=0.55:duration=0.26",
                "highpass=f=180,lowpass=f=2400,afade=t=in:st=0:d=0.09,afade=t=out:st=0.11:d=0.15:curve=tri,volume=1.7",
            ),
            Self::Shutter => (
                "anoisesrc=color=white:amplitude=0.4:duration=0.07",
                "highpass=f=1400,afade=t=in:st=0:d=0.004,afade=t=out:st=0.01:d=0.06:curve=exp,volume=1.5",
            ),
            Self::Bleep => (
                "sine=frequency=784:duration=0.16",
                "afade=t=in:st=0:d=0.006,afade=t=out:st=0.05:d=0.11,volume=0.75",
            ),
            Self::Thud => (
                "sine=frequency=96:duration=0.34",
                "afade=t=out:st=0.02:d=0.32:curve=exp,lowpass=f=260,volume=1.9",
            ),
            Self::Flash => (
                "anoisesrc=color=brown:amplitude=0.6:duration=0.5",
                "afade=t=in:st=0:d=0.36,afade=t=out:st=0.38:d=0.12,volume=1.5",
            ),
        }
    }
}

/// A sound effect placed on the teaser timeline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecapSfxCue {
    pub effect: RecapSfx,
    pub start_us: i64,
    pub gain: f32,
}

/// Procedural layer drawn above the cells: film perforations or the closing flash.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecapOverlayKind {
    FilmstripPerforation,
    ClosingFlash,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecapOverlay {
    pub kind: RecapOverlayKind,
    pub start_us: i64,
    pub duration_us: i64,
    pub fade_in_us: i64,
    pub fade_out_us: i64,
}

/// Everything a style needs, expressed in source pixels and microseconds.
#[derive(Clone, Debug, PartialEq)]
pub struct RecapStoryboard {
    pub total_us: i64,
    pub track_count: usize,
    pub band_height_fraction: f64,
    pub cells: Vec<RecapCell>,
    pub sfx: Vec<RecapSfxCue>,
    pub overlay: Option<RecapOverlay>,
}

impl RecapStoryboard {
    pub fn effects(&self) -> Vec<RecapSfx> {
        self.sfx
            .iter()
            .map(|cue| cue.effect)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
    }
}

/// Lays the planned shots out for one of the four styles.
pub fn storyboard_recap(
    style: RecapStyle,
    frames: &[RecapFrame],
    width: u32,
    height: u32,
    include_sfx: bool,
) -> Result<RecapStoryboard, String> {
    if frames.is_empty() {
        return Err("Aucun plan à animer pour le teaser.".to_owned());
    }
    let (canvas_width, canvas_height) = (f64::from(width.max(2)), f64::from(height.max(2)));
    let total_us = frames
        .iter()
        .map(|frame| frame.shot.on_screen_us.max(1))
        .sum::<i64>();
    if total_us <= 1 {
        return Err("La durée du teaser est trop courte pour être animée.".to_owned());
    }
    let count = frames.len();
    let mut storyboard = RecapStoryboard {
        total_us,
        track_count: 1,
        band_height_fraction: 1.0,
        cells: Vec::with_capacity(count),
        sfx: Vec::new(),
        overlay: None,
    };

    match style {
        RecapStyle::FlashZapping => {
            let mut cursor = 0_i64;
            for frame in frames {
                let step = frame.shot.on_screen_us.max(1);
                let (from, to) = if frame.shot.shot_index % 2 == 0 {
                    (1.0, FLASH_PUNCH_SCALE)
                } else {
                    (FLASH_PUNCH_SCALE, 1.0)
                };
                storyboard.cells.push(RecapCell {
                    shot_index: frame.shot.shot_index,
                    start_us: cursor,
                    duration_us: step,
                    track_index: 0,
                    rotation_degrees: 0.0,
                    keys: vec![
                        RecapMotionKey {
                            offset_us: 0,
                            offset_x: 0.0,
                            offset_y: 0.0,
                            scale: from,
                            opacity: 1.0,
                            easing: KeyframeInterpolation::Linear,
                        },
                        RecapMotionKey {
                            offset_us: step - 1,
                            offset_x: 0.0,
                            offset_y: 0.0,
                            scale: to,
                            opacity: 1.0,
                            easing: KeyframeInterpolation::Linear,
                        },
                    ],
                });
                if include_sfx && cursor > 0 {
                    storyboard.sfx.push(RecapSfxCue {
                        effect: RecapSfx::Woosh,
                        start_us: cursor,
                        gain: 0.45,
                    });
                }
                cursor += step;
            }
        }
        RecapStyle::FilmstripSlide => {
            let visible = count.min(FILMSTRIP_VISIBLE_CELLS).max(1);
            let cell_scale = 1.0 / f64::from(visible as u32);
            let cell_width = canvas_width * cell_scale;
            let strip_width = cell_width * f64::from(count as u32);
            let travel = (canvas_width + strip_width) / 2.0;
            for (index, frame) in frames.iter().enumerate() {
                let local_x = (f64::from(index as u32) + 0.5) * cell_width - strip_width / 2.0;
                storyboard.cells.push(RecapCell {
                    shot_index: frame.shot.shot_index,
                    start_us: 0,
                    duration_us: total_us,
                    track_index: index,
                    rotation_degrees: 0.0,
                    keys: vec![
                        RecapMotionKey {
                            offset_us: 0,
                            offset_x: local_x + travel,
                            offset_y: 0.0,
                            scale: cell_scale,
                            opacity: 1.0,
                            easing: KeyframeInterpolation::Linear,
                        },
                        RecapMotionKey {
                            offset_us: total_us - 1,
                            offset_x: local_x - travel,
                            offset_y: 0.0,
                            scale: cell_scale,
                            opacity: 1.0,
                            easing: KeyframeInterpolation::Linear,
                        },
                    ],
                });
                if include_sfx {
                    // One frame advance each time a cell crosses the centre of the band.
                    let crossing = local_x + travel;
                    let at = (total_us as f64 * crossing / (2.0 * travel)).round() as i64;
                    storyboard.sfx.push(RecapSfxCue {
                        effect: RecapSfx::Shutter,
                        start_us: at.clamp(0, total_us - 1),
                        gain: 0.4,
                    });
                }
            }
            storyboard.track_count = count + 1;
            storyboard.band_height_fraction = cell_scale;
            storyboard.overlay = Some(RecapOverlay {
                kind: RecapOverlayKind::FilmstripPerforation,
                start_us: 0,
                duration_us: total_us,
                fade_in_us: 0,
                fade_out_us: 0,
            });
        }
        RecapStyle::GridMosaic => {
            let columns = if count <= 4 { 2 } else { 3 };
            let rows = count.div_ceil(columns);
            let cell_scale =
                (1.0 / f64::from(columns as u32)).min(1.0 / f64::from(rows as u32)) * MOSAIC_GAP;
            let cell_width = canvas_width / f64::from(columns as u32);
            let cell_height = canvas_height / f64::from(rows as u32);
            let stagger = (total_us as f64 * 0.45) / f64::from(count as u32);
            let reveal_us = (total_us / 8).clamp(80_000, 240_000);
            let zoom_us = (total_us as f64 * MOSAIC_ZOOM_AT) as i64;
            let fade_us = ((total_us - zoom_us) / 3).clamp(60_000, 220_000);
            let centre = (0..count)
                .min_by(|left, right| {
                    distance_to_grid_centre(*left, columns, rows)
                        .total_cmp(&distance_to_grid_centre(*right, columns, rows))
                })
                .unwrap_or(0);
            for (index, frame) in frames.iter().enumerate() {
                let offset_x =
                    (f64::from((index % columns) as u32) + 0.5) * cell_width - canvas_width / 2.0;
                let offset_y =
                    (f64::from((index / columns) as u32) + 0.5) * cell_height - canvas_height / 2.0;
                let start_us = (stagger * f64::from(index as u32)).round() as i64;
                let duration_us = (total_us - start_us).max(1);
                let last_us = duration_us - 1;
                let zoom_at = (zoom_us - start_us).clamp(1, last_us);
                let mut keys = vec![
                    RecapMotionKey {
                        offset_us: 0,
                        offset_x,
                        offset_y,
                        scale: cell_scale * 0.86,
                        opacity: 0.0,
                        easing: KeyframeInterpolation::Linear,
                    },
                    RecapMotionKey {
                        offset_us: reveal_us.min(last_us),
                        offset_x,
                        offset_y,
                        scale: cell_scale,
                        opacity: 1.0,
                        easing: KeyframeInterpolation::Linear,
                    },
                    RecapMotionKey {
                        offset_us: zoom_at,
                        offset_x,
                        offset_y,
                        scale: cell_scale,
                        opacity: 1.0,
                        easing: if index == centre {
                            KeyframeInterpolation::CubicBezier {
                                x1: 0.2,
                                y1: 0.0,
                                x2: 0.2,
                                y2: 1.0,
                            }
                        } else {
                            KeyframeInterpolation::Linear
                        },
                    },
                    RecapMotionKey {
                        offset_us: if index == centre {
                            last_us
                        } else {
                            (zoom_at + fade_us).min(last_us)
                        },
                        offset_x: if index == centre { 0.0 } else { offset_x },
                        offset_y: if index == centre { 0.0 } else { offset_y },
                        scale: if index == centre { 1.0 } else { cell_scale },
                        opacity: if index == centre { 1.0 } else { 0.0 },
                        easing: KeyframeInterpolation::Linear,
                    },
                ];
                keys.dedup_by(|previous, current| previous.offset_us == current.offset_us);
                storyboard.cells.push(RecapCell {
                    shot_index: frame.shot.shot_index,
                    start_us,
                    duration_us,
                    track_index: index,
                    rotation_degrees: 0.0,
                    keys,
                });
                if include_sfx {
                    storyboard.sfx.push(RecapSfxCue {
                        effect: RecapSfx::Bleep,
                        start_us,
                        gain: 0.38,
                    });
                }
            }
            if include_sfx {
                storyboard.sfx.push(RecapSfxCue {
                    effect: RecapSfx::Woosh,
                    start_us: zoom_us.min(total_us - 1),
                    gain: 0.5,
                });
            }
            storyboard.track_count = count;
            storyboard.band_height_fraction = cell_scale;
        }
        RecapStyle::InvestigationCards => {
            let offsets_x = [0.0, 0.07, -0.06, 0.03, -0.02, 0.05];
            let offsets_y = [0.04, -0.03, 0.02, 0.05, -0.05, 0.0];
            let rotations = [-5.0, 4.0, -3.0, 6.0, -6.5, 3.5];
            let stagger = (total_us as f64 * 0.65) / f64::from(count as u32);
            let fall_us = (total_us / 6).clamp(140_000, 320_000);
            let lift_us = canvas_height * 0.75;
            let mut last_landing_us = 0;
            for (index, frame) in frames.iter().enumerate() {
                let offset_x = offsets_x[index % offsets_x.len()] * canvas_width;
                let offset_y = offsets_y[index % offsets_y.len()] * canvas_height;
                let start_us = (stagger * f64::from(index as u32)).round() as i64;
                let duration_us = (total_us - start_us).max(1);
                let last_us = duration_us - 1;
                let landing_us = fall_us.min(last_us);
                storyboard.cells.push(RecapCell {
                    shot_index: frame.shot.shot_index,
                    start_us,
                    duration_us,
                    track_index: index,
                    rotation_degrees: rotations[index % rotations.len()],
                    keys: vec![
                        RecapMotionKey {
                            offset_us: 0,
                            offset_x,
                            offset_y: offset_y - lift_us,
                            scale: CARD_SCALE,
                            opacity: 0.0,
                            easing: KeyframeInterpolation::Linear,
                        },
                        RecapMotionKey {
                            offset_us: (landing_us / 3).max(1).min(last_us),
                            offset_x,
                            offset_y: offset_y - lift_us * 0.15,
                            scale: CARD_SCALE,
                            opacity: 1.0,
                            easing: KeyframeInterpolation::CubicBezier {
                                x1: 0.3,
                                y1: 0.0,
                                x2: 0.4,
                                y2: 1.0,
                            },
                        },
                        RecapMotionKey {
                            offset_us: landing_us,
                            offset_x,
                            offset_y,
                            scale: CARD_SCALE,
                            opacity: 1.0,
                            easing: KeyframeInterpolation::Linear,
                        },
                        RecapMotionKey {
                            offset_us: last_us,
                            offset_x,
                            offset_y,
                            scale: CARD_SCALE,
                            opacity: 1.0,
                            easing: KeyframeInterpolation::Linear,
                        },
                    ],
                });
                if include_sfx {
                    storyboard.sfx.push(RecapSfxCue {
                        effect: RecapSfx::Thud,
                        start_us: (start_us + landing_us).min(total_us - 1),
                        gain: 0.5,
                    });
                }
                last_landing_us = start_us + landing_us;
            }
            let flash_start = (last_landing_us + total_us / 20).min(total_us - 1);
            let flash_duration = (total_us / 12)
                .clamp(120_000, 260_000)
                .min(total_us - flash_start)
                .max(1);
            storyboard.overlay = Some(RecapOverlay {
                kind: RecapOverlayKind::ClosingFlash,
                start_us: flash_start,
                duration_us: flash_duration,
                fade_in_us: flash_duration / 3,
                fade_out_us: flash_duration * 2 / 3,
            });
            if include_sfx {
                storyboard.sfx.push(RecapSfxCue {
                    effect: RecapSfx::Flash,
                    start_us: flash_start,
                    gain: 0.55,
                });
            }
            storyboard.track_count = count + 1;
            storyboard.band_height_fraction = CARD_SCALE;
        }
    }

    if storyboard.cells.is_empty() {
        return Err("Le style sélectionné n’a produit aucun plan.".to_owned());
    }
    storyboard.track_count = storyboard.track_count.max(1);
    Ok(storyboard)
}

fn distance_to_grid_centre(index: usize, columns: usize, rows: usize) -> f64 {
    let horizontal = (index % columns) as f64 - (f64::from(columns as u32) - 1.0) / 2.0;
    let vertical = (index / columns) as f64 - (f64::from(rows.max(1) as u32) - 1.0) / 2.0;
    horizontal * horizontal + vertical * vertical
}

/// A synthesised effect ready to be referenced by a teaser composition.
#[derive(Clone, Debug)]
pub struct PreparedSfx {
    pub effect: RecapSfx,
    pub path: PathBuf,
    pub sha256: String,
    pub duration_us: i64,
}

/// A procedurally drawn overlay, generated locally so the styles stay recognisable
/// without importing a graphic pack.
#[derive(Clone, Debug)]
pub struct PreparedOverlay {
    pub kind: RecapOverlayKind,
    pub path: PathBuf,
    pub sha256: String,
    pub width: u32,
    pub height: u32,
}

/// Writes the overlay PNG of a style inside the teaser workspace.
pub fn prepare_recap_overlay(
    workspace: &RecapWorkspace,
    overlay: &RecapOverlay,
    width: u32,
    height: u32,
    band_height_fraction: f64,
) -> Result<PreparedOverlay, String> {
    let media_dir = workspace.media_dir();
    fs::create_dir_all(&media_dir)
        .map_err(|error| format!("Impossible de préparer les calques du teaser : {error}"))?;
    let path = match overlay.kind {
        RecapOverlayKind::FilmstripPerforation => {
            write_filmstrip_overlay_png(&media_dir, width, height, band_height_fraction)?
        }
        RecapOverlayKind::ClosingFlash => write_flash_overlay_png(&media_dir, width, height)?,
    };
    let (drawn_width, drawn_height) = image::image_dimensions(&path)
        .map_err(|error| format!("Calque du teaser illisible : {error}"))?;
    Ok(PreparedOverlay {
        kind: overlay.kind,
        width: drawn_width,
        height: drawn_height,
        sha256: super::media::hash_file(&path)?,
        path,
    })
}

fn write_filmstrip_overlay_png(
    media_dir: &Path,
    width: u32,
    height: u32,
    band_height_fraction: f64,
) -> Result<PathBuf, String> {
    use image::{ImageBuffer, Rgba, RgbaImage};

    // The strip keeps `band_height_fraction` of the canvas height in the middle; the rest
    // becomes the black negative border with its punched holes.
    let band = (((1.0 - band_height_fraction.clamp(0.1, 0.9)) / 2.0) * f64::from(height))
        .round()
        .max(1.0) as u32;
    let band = band.min(height.saturating_sub(1) / 2).max(1);
    let hole_width = (f64::from(width) * 0.028).round().max(1.0) as u32;
    let hole_height = (f64::from(band) * 0.34).round().max(1.0) as u32;
    let pitch = (f64::from(width) * 0.075).round().max(1.0) as u32;
    let frame_colour = Rgba([9, 9, 11, 255]);
    let hole_colour = Rgba([226, 224, 214, 235]);
    let mut canvas: RgbaImage = ImageBuffer::from_pixel(width, height, Rgba([0, 0, 0, 0]));
    for y in 0..height {
        let in_border = y < band || y >= height - band;
        if !in_border {
            continue;
        }
        let border_top = if y < band { 0 } else { height - band };
        let local_y = y - border_top;
        let in_hole_row =
            local_y >= (band - hole_height) / 2 && local_y < (band - hole_height) / 2 + hole_height;
        for x in 0..width {
            let phase = x % pitch;
            let in_hole = in_hole_row
                && phase >= (pitch - hole_width) / 2
                && phase < (pitch - hole_width) / 2 + hole_width;
            canvas.put_pixel(x, y, if in_hole { hole_colour } else { frame_colour });
        }
    }
    save_png(&canvas, &media_dir.join("recap-perforation.png"))
}

fn write_flash_overlay_png(media_dir: &Path, width: u32, height: u32) -> Result<PathBuf, String> {
    use image::{ImageBuffer, RgbaImage};

    // The renderer covers the canvas with this layer, so a small opaque white tile gives the
    // same full-frame flash while staying far from the media size ceiling.
    let canvas: RgbaImage = ImageBuffer::from_pixel(
        width.min(32).max(2),
        height.min(32).max(2),
        image::Rgba([255, 255, 255, 255]),
    );
    save_png(&canvas, &media_dir.join("recap-flash-frame.png"))
}

fn save_png(canvas: &image::RgbaImage, path: &Path) -> Result<PathBuf, String> {
    canvas
        .save(path)
        .map_err(|error| format!("Impossible de générer le calque du teaser : {error}"))?;
    Ok(path.to_path_buf())
}

/// Renders each sound effect of the storyboard with FFmpeg's lavfi sources.
pub fn synthesize_recap_sfx(
    workspace: &RecapWorkspace,
    storyboard: &RecapStoryboard,
) -> Result<BTreeMap<RecapSfx, PreparedSfx>, String> {
    let media_dir = workspace.media_dir();
    fs::create_dir_all(&media_dir)
        .map_err(|error| format!("Impossible de préparer les effets du teaser : {error}"))?;
    let mut prepared = BTreeMap::new();
    for effect in storyboard.effects() {
        let path = media_dir.join(effect.file_name());
        let (source, chain) = effect.lavfi();
        let args = [
            "-hide_banner".to_owned(),
            "-loglevel".to_owned(),
            "error".to_owned(),
            "-y".to_owned(),
            "-f".to_owned(),
            "lavfi".to_owned(),
            "-i".to_owned(),
            source.to_owned(),
            "-af".to_owned(),
            chain.to_owned(),
            "-ar".to_owned(),
            SFX_SAMPLE_RATE.to_string(),
            "-ac".to_owned(),
            "2".to_owned(),
            "-c:a".to_owned(),
            "pcm_s16le".to_owned(),
            path.to_string_lossy().into_owned(),
        ];
        let output = crate::worker::run_scheduled_media_command("ffmpeg", &args, 256 * 1024)
            .map_err(|error| format!("Impossible de générer « {effect:?} » : {error}"))?;
        if output.status != 0 || !path.is_file() {
            let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            return Err(if detail.is_empty() {
                format!("FFmpeg n’a produit aucun effet sonore pour « {effect:?} ».")
            } else {
                format!("FFmpeg a refusé « {effect:?} » : {detail}")
            });
        }
        let metadata = inspect_composition_asset_media(&path, CompositionAssetKind::Audio)
            .map_err(|error| format!("Effet du teaser illisible : {error}"))?;
        prepared.insert(
            effect,
            PreparedSfx {
                effect,
                sha256: super::media::hash_file(&path)?,
                duration_us: metadata.duration_us,
                path,
            },
        );
    }
    Ok(prepared)
}

/// Builds the detached composition the runner bakes.
pub fn build_recap_composition(
    source: &Composition,
    workspace: &RecapWorkspace,
    config: &TimelineRecapConfig,
    frames: &[RecapFrame],
    storyboard: &RecapStoryboard,
    sfx: &BTreeMap<RecapSfx, PreparedSfx>,
    overlay: Option<&PreparedOverlay>,
) -> Result<Composition, String> {
    config.validate()?;
    let mut composition =
        Composition::blank(&workspace.project_id, &recap_composition_name(config.style));
    composition.composition_id = workspace.teaser_composition_id.clone();
    composition.render_engine = CompositionRenderEngine::NativeUnified;
    composition.width = source.width;
    composition.height = source.height;
    composition.aspect_ratio = source.aspect_ratio;
    composition.fps_num = source.fps_num.max(1);
    composition.fps_den = source.fps_den.max(1);
    composition.tracks = (0..storyboard.track_count)
        .map(|index| CompositionTrack {
            track_id: recap_track_id(index),
            name: format!("Teaser {}", index + 1),
            locked: false,
            visible: true,
            muted: false,
        })
        .collect();
    if config.include_sfx {
        composition.tracks.push(CompositionTrack {
            track_id: RECAP_SFX_TRACK.to_owned(),
            name: "Bruitages".to_owned(),
            locked: false,
            visible: true,
            muted: false,
        });
    }

    let mut pending_keys: Vec<PendingKey> = Vec::new();
    for cell in &storyboard.cells {
        let Some(frame) = frames
            .iter()
            .find(|frame| frame.shot.shot_index == cell.shot_index)
        else {
            return Err(format!(
                "Le plan {} du teaser n’a aucune image à afficher.",
                cell.shot_index
            ));
        };
        let asset_id = format!("recap-frame-{:03}", cell.shot_index);
        composition.assets.push(CompositionAsset {
            asset_id: asset_id.clone(),
            kind: CompositionAssetKind::Image,
            name: frame
                .path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| format!("shot-{:03}.png", cell.shot_index)),
            path: frame.path.to_string_lossy().into_owned(),
            sha256: frame.sha256.clone(),
            duration_us: 1_000_000,
            width: frame.width,
            height: frame.height,
            fps_num: 1,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        let clip_id = format!("recap-shot-{:03}", cell.shot_index);
        composition.image_clips.push(ImageClip {
            clip_id: clip_id.clone(),
            asset_id,
            track_id: recap_track_id(cell.track_index),
            start_us: cell.start_us,
            duration_us: cell.duration_us.max(1),
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
        composition
            .set_media_fit_mode(&clip_id, MediaFitMode::Cover)
            .map_err(|error| format!("Cadrage du teaser refusé : {error}"))?;
        if cell.rotation_degrees != 0.0 {
            pending_keys.push(PendingKey {
                clip_id: clip_id.clone(),
                property: AnimationProperty::RotationDegrees,
                offset_us: 0,
                value: cell.rotation_degrees,
                easing: KeyframeInterpolation::Hold,
            });
        }
        for key in &cell.keys {
            for (property, value) in [
                (AnimationProperty::PositionX, key.offset_x),
                (AnimationProperty::PositionY, key.offset_y),
                (AnimationProperty::ScaleX, key.scale),
                (AnimationProperty::ScaleY, key.scale),
                (AnimationProperty::Opacity, key.opacity),
            ] {
                pending_keys.push(PendingKey {
                    clip_id: clip_id.clone(),
                    property,
                    offset_us: key.offset_us,
                    value,
                    easing: key.easing.clone(),
                });
            }
        }
    }

    if let (Some(overlay), Some(layer)) = (overlay, storyboard.overlay.as_ref()) {
        let asset_id = match overlay.kind {
            RecapOverlayKind::FilmstripPerforation => "recap-perforation",
            RecapOverlayKind::ClosingFlash => "recap-flash-frame",
        }
        .to_owned();
        composition.assets.push(CompositionAsset {
            asset_id: asset_id.clone(),
            kind: CompositionAssetKind::Image,
            name: asset_id.clone(),
            path: overlay.path.to_string_lossy().into_owned(),
            sha256: overlay.sha256.clone(),
            duration_us: 1_000_000,
            width: overlay.width,
            height: overlay.height,
            fps_num: 1,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        let clip_id = format!("{asset_id}-clip");
        composition.image_clips.push(ImageClip {
            clip_id: clip_id.clone(),
            asset_id,
            track_id: recap_track_id(storyboard.track_count.saturating_sub(1)),
            start_us: layer.start_us,
            duration_us: layer.duration_us.max(1),
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
        composition
            .set_media_fit_mode(&clip_id, MediaFitMode::Cover)
            .map_err(|error| format!("Cadrage du teaser refusé : {error}"))?;
        if layer.kind == RecapOverlayKind::ClosingFlash {
            for (offset_us, value) in [
                (0, 0.0),
                (layer.fade_in_us.max(1), 1.0),
                (layer.duration_us - layer.fade_out_us, 0.0),
            ] {
                pending_keys.push(PendingKey {
                    clip_id: clip_id.clone(),
                    property: AnimationProperty::Opacity,
                    offset_us: offset_us.max(1),
                    value,
                    easing: KeyframeInterpolation::Linear,
                });
            }
        }
    }

    if config.include_sfx {
        for prepared in sfx.values() {
            let asset_id = format!(
                "recap-{}",
                prepared.effect.file_name().trim_end_matches(".wav")
            );
            composition.assets.push(CompositionAsset {
                asset_id: asset_id.clone(),
                kind: CompositionAssetKind::Audio,
                name: prepared.effect.file_name().to_owned(),
                path: prepared.path.to_string_lossy().into_owned(),
                sha256: prepared.sha256.clone(),
                duration_us: prepared.duration_us,
                width: 0,
                height: 0,
                fps_num: 0,
                fps_den: 1,
                waveform_path: None,
                source_path: None,
            });
            let mut cues = storyboard
                .sfx
                .iter()
                .filter(|cue| cue.effect == prepared.effect)
                .copied()
                .collect::<Vec<_>>();
            cues.sort_by_key(|cue| cue.start_us);
            for (index, cue) in cues.iter().enumerate() {
                debug_assert!(
                    (0..storyboard.total_us).contains(&cue.start_us),
                    "un style a posé un effet hors du plan du teaser : {cue:?}"
                );
                if cue.start_us < 0 || cue.start_us >= storyboard.total_us {
                    continue;
                }
                // The effects share one track, where the schema forbids overlapping clips.
                let ceiling = cues
                    .get(index + 1)
                    .map(|next| next.start_us.saturating_sub(cue.start_us))
                    .unwrap_or(storyboard.total_us - cue.start_us)
                    .max(1);
                composition.audio_clips.push(AudioClip {
                    clip_id: format!("{}-{:02}", asset_id, index),
                    asset_id: asset_id.clone(),
                    track_id: RECAP_SFX_TRACK.to_owned(),
                    kind: AudioClipKind::Effect,
                    start_us: cue.start_us,
                    source_in_us: 0,
                    duration_us: cue_duration_us(prepared.duration_us, ceiling),
                    gain: cue.gain,
                    fade_in_us: 0,
                    fade_out_us: 0,
                    narration_text: String::new(),
                    voiceover_generation: None,
                });
            }
        }
    }

    commit_keyframes(&mut composition, &pending_keys)?;
    animation::validate_keyframes(&composition)?;
    composition.validate()?;
    Ok(composition)
}

const RECAP_SFX_TRACK: &str = "recap-sfx";

struct PendingKey {
    clip_id: String,
    property: AnimationProperty,
    offset_us: i64,
    value: f64,
    easing: KeyframeInterpolation,
}

/// Turns storyboard waypoints into composition keyframes.
///
/// Waypoints are snapped to frames and a frame already carrying a value for the same
/// property keeps the later waypoint, so the animation always ends where the layout says.
fn commit_keyframes(composition: &mut Composition, pending: &[PendingKey]) -> Result<(), String> {
    let mut emitted: HashMap<(String, AnimationProperty, u32), usize> = HashMap::new();
    for key in pending {
        let duration_us = composition
            .image_clips
            .iter()
            .find(|clip| clip.clip_id == key.clip_id)
            .map(|clip| clip.duration_us)
            .ok_or("Une animation du teaser pointe vers un clip absent.".to_owned())?;
        let frame = animation::us_to_frame(composition, key.offset_us)
            .min(animation::max_keyframe_frame(composition, duration_us));
        if let Some(index) = emitted.get(&(key.clip_id.clone(), key.property, frame)) {
            let stored = &mut composition.keyframes[*index];
            stored.value = key.value;
            stored.interpolation = key.easing.clone();
            continue;
        }
        emitted.insert(
            (key.clip_id.clone(), key.property, frame),
            composition.keyframes.len(),
        );
        composition.keyframes.push(CompositionKeyframe {
            keyframe_id: format!("recap-kf-{}", composition.keyframes.len()),
            clip_id: key.clip_id.clone(),
            property: key.property,
            frame,
            value: key.value,
            interpolation: key.easing.clone(),
        });
    }
    Ok(())
}

pub fn recap_composition_name(style: RecapStyle) -> String {
    format!("Teaser · {}", style.label())
}

fn recap_track_id(index: usize) -> String {
    format!("recap-{}", index + 1)
}

/// Keeps an effect inside its own length and inside the gap before the next one.
fn cue_duration_us(effect_duration_us: i64, ceiling_us: i64) -> i64 {
    effect_duration_us.min(ceiling_us).max(1)
}

/// Result of a completed bake, ready to be imported on the real timeline.
/// The asset itself is described by the canonical importer, which probes and hashes the file once.
#[derive(Clone, Debug)]
pub struct BakedRecap {
    pub path: PathBuf,
    /// Content key of the bake, so the inserted clip can point back at the file it came from.
    pub render_key: String,
}

/// Prepares the media, compiles the style and bakes it through the Studio runner.
///
/// Blocking: call it from a worker thread. `progress` receives the runner status lines.
pub fn render_recap(
    source: &Composition,
    workspace: &RecapWorkspace,
    config: &TimelineRecapConfig,
    frames: &[RecapFrame],
    progress: &mut dyn FnMut(String),
    cancel: &AtomicBool,
) -> Result<BakedRecap, String> {
    let storyboard = storyboard_recap(
        config.style,
        frames,
        source.width,
        source.height,
        config.include_sfx,
    )?;
    let overlay = match storyboard.overlay {
        Some(layer) => Some(prepare_recap_overlay(
            workspace,
            &layer,
            source.width,
            source.height,
            storyboard.band_height_fraction,
        )?),
        None => None,
    };
    let sfx = if config.include_sfx {
        synthesize_recap_sfx(workspace, &storyboard)?
    } else {
        BTreeMap::new()
    };
    let composition = build_recap_composition(
        source,
        workspace,
        config,
        frames,
        &storyboard,
        &sfx,
        overlay.as_ref(),
    )?;
    progress("Composition du teaser prête, rendu…".to_owned());
    let manifest_bytes = serde_json::to_vec(&composition)
        .map_err(|error| format!("Impossible de préparer le manifeste du teaser : {error}"))?;
    let (render_start_us, render_end_us) = align_recap_range(&composition, storyboard.total_us)?;
    let job = BakeJob::prepare(
        &composition,
        manifest_bytes,
        render_start_us,
        render_end_us,
        RECAP_CACHE_DIR,
        RECAP_RENDER_VERSION,
        &RECAP_VOCABULARY,
        cancel,
    )?;
    job.run(progress, cancel)?;
    Ok(BakedRecap {
        render_key: job.key().to_owned(),
        path: job.output_path().to_path_buf(),
    })
}

/// Snaps the teaser length to whole frames so the runner range matches the timeline.
fn align_recap_range(composition: &Composition, total_us: i64) -> Result<(i64, i64), String> {
    let frames = animation::us_to_frame(composition, total_us).max(1);
    let end_us = animation::frame_to_us(composition, frames);
    if end_us <= 0 {
        return Err("La durée du teaser ne contient aucune image.".to_owned());
    }
    Ok((0, end_us))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        CompositionAspectRatio, RecapPlacement, RecapScope, RecapShot, RecapSource, RecapSourceKind,
    };
    use std::collections::HashSet;

    /// Dossier temporaire supprimé même quand une assertion échoue.
    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(label: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("track-content-{label}-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&path).expect("le dossier temporaire du teaser se crée");
            Self { path }
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn frame(shot_index: usize, on_screen_us: i64) -> RecapFrame {
        RecapFrame {
            shot: RecapShot {
                source: RecapSource {
                    clip_id: format!("clip-{shot_index}"),
                    asset_id: format!("asset-{shot_index}"),
                    track_id: "track-v1".to_owned(),
                    kind: RecapSourceKind::Image,
                    timeline_start_us: 0,
                    duration_us: on_screen_us,
                    source_probe_us: 0,
                    source_asset_path: format!("C:/media/{shot_index}.png"),
                    source_duration_us: 1_000_000,
                    source_fps_num: 30,
                    source_fps_den: 1,
                },
                shot_index,
                on_screen_us,
            },
            path: PathBuf::from(format!("C:/teaser/shot-{shot_index:03}.png")),
            sha256: format!("{shot_index:0>64}"),
            width: 1920,
            height: 1080,
        }
    }

    fn planned(count: usize, on_screen_us: i64) -> Vec<RecapFrame> {
        (0..count).map(|index| frame(index, on_screen_us)).collect()
    }

    fn config(style: RecapStyle, include_sfx: bool) -> TimelineRecapConfig {
        TimelineRecapConfig {
            scope: RecapScope::AllVisibleTracks,
            style,
            duration_us: 3_000_000,
            include_sfx,
            placement: RecapPlacement::Playhead,
        }
    }

    fn source_composition() -> Composition {
        let mut composition = Composition::blank("project-teaser", "Montage source");
        composition.width = 1920;
        composition.height = 1080;
        composition.aspect_ratio = Some(CompositionAspectRatio::Landscape16x9);
        composition
    }

    /// The builder only needs the ids of the teaser folder; nothing touches the disk.
    fn fixture_workspace() -> RecapWorkspace {
        RecapWorkspace::for_test(
            "project-teaser".to_owned(),
            "2f1c6a1e-9c4a-4b47-a3c1-6d0f1c0f9a11".to_owned(),
        )
    }

    fn prepared_effect(effect: RecapSfx, path: &str, duration_us: i64) -> PreparedSfx {
        PreparedSfx {
            effect,
            path: PathBuf::from(path),
            sha256: "b".repeat(64),
            duration_us,
        }
    }

    #[test]
    fn flash_zapping_cuts_from_cell_to_cell_without_overlap() {
        let storyboard = storyboard_recap(
            RecapStyle::FlashZapping,
            &planned(5, 600_000),
            1920,
            1080,
            true,
        )
        .unwrap();
        assert_eq!(storyboard.total_us, 3_000_000);
        assert_eq!(storyboard.cells.len(), 5);
        assert_eq!(storyboard.track_count, 1);
        let mut previous_end = 0;
        for cell in &storyboard.cells {
            assert_eq!(cell.track_index, 0, "zapping keeps a single cutting track");
            assert_eq!(cell.start_us, previous_end);
            previous_end = cell.start_us + cell.duration_us;
            let scales = cell.keys.iter().map(|key| key.scale).collect::<Vec<_>>();
            assert_eq!(scales.len(), 2);
            assert_ne!(scales[0], scales[1], "every cell punches either in or out");
            assert!(
                (scales[0] - 1.0).abs() < 0.001 || (scales[0] - FLASH_PUNCH_SCALE).abs() < 0.001
            );
        }
        // Four cuts, so four micro-wooshs: the first cell has nothing to cut from.
        assert_eq!(storyboard.sfx.len(), 4);
        assert!(storyboard.overlay.is_none());
    }

    #[test]
    fn filmstrip_slide_shares_one_band_and_travels_left() {
        let storyboard = storyboard_recap(
            RecapStyle::FilmstripSlide,
            &planned(4, 750_000),
            1920,
            1080,
            false,
        )
        .unwrap();
        assert_eq!(storyboard.cells.len(), 4);
        assert_eq!(storyboard.sfx.len(), 0);
        let scale = storyboard.cells[0].keys[0].scale;
        let travel = (1920.0 + 4.0 * 1920.0 * scale) / 2.0;
        let mut entering = storyboard
            .cells
            .iter()
            .map(|cell| cell.keys[0].offset_x)
            .collect::<Vec<_>>();
        for cell in &storyboard.cells {
            assert_eq!(cell.duration_us, storyboard.total_us, "the band never cuts");
            assert_eq!(cell.keys[0].offset_y, 0.0);
            assert_eq!(cell.keys[1].offset_x, cell.keys[0].offset_x - 2.0 * travel);
            assert!(cell.keys[0].offset_x > 0.0, "cells enter from the right");
        }
        entering.sort_by(|left, right| left.total_cmp(right));
        assert_eq!(entering.len(), 4);
        assert!(
            entering.windows(2).all(|pair| pair[1] > pair[0]),
            "cells follow each other in the band"
        );
        assert_eq!(
            storyboard.overlay.map(|layer| layer.kind),
            Some(RecapOverlayKind::FilmstripPerforation)
        );
        assert_eq!(
            storyboard.track_count, 5,
            "four cells plus the perforations"
        );
        assert_eq!(storyboard.band_height_fraction, scale);
    }

    #[test]
    fn filmstrip_ticks_once_per_cell_as_it_crosses_the_centre() {
        let storyboard = storyboard_recap(
            RecapStyle::FilmstripSlide,
            &planned(3, 1_000_000),
            1920,
            1080,
            true,
        )
        .unwrap();
        assert_eq!(storyboard.sfx.len(), 3);
        assert!(
            storyboard
                .sfx
                .iter()
                .all(|cue| cue.effect == RecapSfx::Shutter)
        );
        let mut starts = storyboard
            .sfx
            .iter()
            .map(|cue| cue.start_us)
            .collect::<Vec<_>>();
        starts.sort_unstable();
        assert_eq!(starts, vec![1_000_000, 1_500_000, 2_000_000]);
    }

    #[test]
    fn dynamic_mosaic_builds_a_grid_then_hands_the_frame_to_the_centre_cell() {
        let storyboard = storyboard_recap(
            RecapStyle::GridMosaic,
            &planned(4, 750_000),
            1920,
            1080,
            true,
        )
        .unwrap();
        assert_eq!(storyboard.cells.len(), 4);
        assert_eq!(storyboard.track_count, 4);
        let centre = storyboard
            .cells
            .iter()
            .find(|cell| cell.keys.last().is_some_and(|key| key.scale > 0.9))
            .expect("one cell takes over the frame");
        let last = centre.keys.last().unwrap();
        assert_eq!((last.offset_x, last.offset_y), (0.0, 0.0));
        assert_eq!(last.scale, 1.0);
        for cell in storyboard
            .cells
            .iter()
            .filter(|cell| cell.shot_index != centre.shot_index)
        {
            assert_eq!(
                cell.keys.last().unwrap().opacity,
                0.0,
                "the others give way"
            );
            assert!(
                cell.keys[0].opacity < cell.keys[1].opacity,
                "cells light up"
            );
            assert_ne!(cell.track_index, centre.track_index);
        }
        // Four reveals plus the sweep of the takeover.
        assert_eq!(storyboard.sfx.len(), 5);
    }

    #[test]
    fn a_nine_cell_mosaic_lays_out_a_full_grid() {
        let storyboard = storyboard_recap(
            RecapStyle::GridMosaic,
            &planned(9, 250_000),
            1920,
            1080,
            false,
        )
        .unwrap();
        let corner = storyboard.cells.first().unwrap();
        assert!(corner.keys[0].offset_x < 0.0 && corner.keys[0].offset_y < 0.0);
        let centre = storyboard.cells[4].keys.last().unwrap();
        assert_eq!((centre.offset_x, centre.offset_y), (0.0, 0.0));
        assert_eq!(storyboard.cells[4].shot_index, 4, "the middle cell wins");
    }

    #[test]
    fn investigation_cards_tilt_then_close_on_a_white_flash() {
        let storyboard = storyboard_recap(
            RecapStyle::InvestigationCards,
            &planned(3, 1_000_000),
            1080,
            1920,
            true,
        )
        .unwrap();
        assert_eq!(storyboard.cells.len(), 3);
        let rotations = storyboard
            .cells
            .iter()
            .map(|cell| cell.rotation_degrees)
            .collect::<Vec<_>>();
        assert!(rotations.windows(2).all(|pair| pair[0] != pair[1]));
        assert!(
            storyboard
                .cells
                .iter()
                .all(|cell| cell.rotation_degrees != 0.0),
            "no card falls straight"
        );
        for cell in &storyboard.cells {
            assert!(
                cell.keys[0].offset_y < cell.keys[2].offset_y,
                "cards fall down"
            );
            assert_eq!(cell.keys[0].opacity, 0.0);
            assert_eq!(cell.keys[2].opacity, 1.0);
        }
        let flash = storyboard.overlay.expect("closing flash");
        assert_eq!(flash.kind, RecapOverlayKind::ClosingFlash);
        assert!(flash.duration_us > 0);
        assert!(flash.start_us + flash.duration_us <= storyboard.total_us);
        assert!(
            storyboard
                .sfx
                .iter()
                .any(|cue| cue.effect == RecapSfx::Thud)
        );
        assert!(
            storyboard
                .sfx
                .iter()
                .any(|cue| cue.effect == RecapSfx::Flash)
        );
    }

    #[test]
    fn every_style_keeps_its_animations_inside_their_own_clips() {
        for style in RecapStyle::ALL {
            let storyboard = storyboard_recap(
                style,
                &planned(style.shot_limit(), 250_000),
                1920,
                1080,
                true,
            )
            .unwrap();
            assert!(!storyboard.cells.is_empty(), "{style:?} lost every plan");
            assert!(storyboard.cells.len() <= style.shot_limit());
            assert!(
                storyboard.track_count <= 32,
                "{style:?} needs a usable track"
            );
            for cell in &storyboard.cells {
                assert!(cell.keys.len() >= 2, "{style:?} must animate {cell:?}");
                let mut previous = -1;
                for key in &cell.keys {
                    assert!(key.offset_us >= previous, "{style:?} keys stay ordered");
                    assert!(
                        key.offset_us < cell.duration_us,
                        "{style:?} key out of its clip"
                    );
                    assert!((0.0..=1.0).contains(&key.opacity), "{style:?} opacity");
                    assert!(key.scale > 0.0 && key.scale <= 20.0, "{style:?} scale");
                    previous = key.offset_us;
                }
            }
            for cue in &storyboard.sfx {
                assert!(cue.start_us >= 0 && cue.start_us < storyboard.total_us);
            }
        }
    }

    #[test]
    fn each_style_brings_its_own_sound_design() {
        // `effects` reports the set of sounds a style uses, in the order the variants are declared.
        let cases = [
            (RecapStyle::FlashZapping, vec![RecapSfx::Woosh]),
            (RecapStyle::FilmstripSlide, vec![RecapSfx::Shutter]),
            (
                RecapStyle::GridMosaic,
                vec![RecapSfx::Woosh, RecapSfx::Bleep],
            ),
            (
                RecapStyle::InvestigationCards,
                vec![RecapSfx::Thud, RecapSfx::Flash],
            ),
        ];
        for (style, expected) in cases {
            let storyboard =
                storyboard_recap(style, &planned(4, 750_000), 1920, 1080, true).unwrap();
            assert_eq!(storyboard.effects(), expected, "{style:?} sound design");
        }
        for effect in RecapSfx::ALL {
            let (source, chain) = effect.lavfi();
            assert!(
                source.starts_with("anoisesrc=") || source.starts_with("sine="),
                "{effect:?} must come from a lavfi source"
            );
            assert!(chain.contains("afade="), "{effect:?} needs an envelope");
            assert!(effect.file_name().ends_with(".wav"));
        }
    }

    #[test]
    fn a_teaser_without_effects_stays_silent() {
        for style in RecapStyle::ALL {
            let storyboard =
                storyboard_recap(style, &planned(4, 750_000), 1920, 1080, false).unwrap();
            assert!(storyboard.sfx.is_empty(), "{style:?} kept effects");
            assert!(storyboard.effects().is_empty());
        }
    }

    #[test]
    fn cue_duration_never_runs_into_the_next_effect() {
        assert_eq!(cue_duration_us(260_000, 200_000), 200_000);
        assert_eq!(cue_duration_us(160_000, 500_000), 160_000);
        assert_eq!(cue_duration_us(50_000, 0), 1);
    }

    #[test]
    fn composed_teaser_is_a_valid_document() {
        let workspace = fixture_workspace();
        let frames = planned(4, 750_000);
        let source = source_composition();
        let config = config(RecapStyle::GridMosaic, true);
        let storyboard =
            storyboard_recap(config.style, &frames, source.width, source.height, true).unwrap();
        let sfx = [(
            RecapSfx::Bleep,
            prepared_effect(RecapSfx::Bleep, "C:/teaser/recap-bleep.wav", 160_000),
        )]
        .into_iter()
        .collect::<BTreeMap<_, _>>();
        let composition = build_recap_composition(
            &source,
            &workspace,
            &config,
            &frames,
            &storyboard,
            &sfx,
            None,
        )
        .unwrap();

        assert_eq!(
            composition.render_engine,
            CompositionRenderEngine::NativeUnified
        );
        assert_eq!(composition.composition_id, workspace.teaser_composition_id);
        assert_eq!(composition.project_id, workspace.project_id);
        assert_eq!((composition.width, composition.height), (1920, 1080));
        assert_eq!(composition.image_clips.len(), 4);
        assert!(composition.video_clips.is_empty());
        assert!(composition.text_clips.is_empty() && composition.quiz_clips.is_empty());
        assert!(!composition.audio_clips.is_empty());
        assert!(
            composition.keyframes.iter().all(|key| matches!(
                key.property,
                AnimationProperty::PositionX
                    | AnimationProperty::PositionY
                    | AnimationProperty::ScaleX
                    | AnimationProperty::ScaleY
                    | AnimationProperty::RotationDegrees
                    | AnimationProperty::Opacity
            )),
            "the runner only knows these six properties"
        );
        let referenced = composition
            .assets
            .iter()
            .map(|asset| asset.asset_id.as_str())
            .collect::<HashSet<_>>();
        for clip in &composition.image_clips {
            assert!(referenced.contains(clip.asset_id.as_str()));
            assert!(
                composition.visual_fit_modes.contains_key(&clip.clip_id),
                "cells keep their cover framing"
            );
        }
        let mut clip_ids = HashSet::new();
        for clip in composition
            .image_clips
            .iter()
            .map(|clip| clip.clip_id.as_str())
            .chain(
                composition
                    .audio_clips
                    .iter()
                    .map(|clip| clip.clip_id.as_str()),
            )
        {
            assert!(clip_ids.insert(clip), "clip ids must stay unique: {clip}");
        }
        assert!(composition.keyframes.len() < 4_000);
        assert_eq!(composition.validate(), Ok(()));
    }

    #[test]
    fn sound_effects_are_truncated_before_the_next_cue_on_the_shared_track() {
        let workspace = fixture_workspace();
        let frames = planned(5, 600_000);
        let source = source_composition();
        let config = config(RecapStyle::FlashZapping, true);
        let storyboard =
            storyboard_recap(config.style, &frames, source.width, source.height, true).unwrap();
        let sfx = [(
            RecapSfx::Woosh,
            prepared_effect(RecapSfx::Woosh, "C:/teaser/recap-woosh.wav", 260_000),
        )]
        .into_iter()
        .collect::<BTreeMap<_, _>>();
        let composition = build_recap_composition(
            &source,
            &workspace,
            &config,
            &frames,
            &storyboard,
            &sfx,
            None,
        )
        .unwrap();

        let mut clips = composition.audio_clips.clone();
        clips.sort_by_key(|clip| clip.start_us);
        assert_eq!(clips.len(), 4);
        for pair in clips.windows(2) {
            assert!(
                pair[0].start_us + pair[0].duration_us <= pair[1].start_us,
                "the shared effects track cannot hold overlapping clips"
            );
        }
        assert!(clips.iter().all(|clip| clip.duration_us <= 260_000));
        assert_eq!(composition.validate(), Ok(()));
    }

    #[test]
    fn a_teaser_without_effects_has_no_audio_clips() {
        let workspace = fixture_workspace();
        let frames = planned(3, 1_000_000);
        let source = source_composition();
        let config = config(RecapStyle::InvestigationCards, false);
        let storyboard =
            storyboard_recap(config.style, &frames, source.width, source.height, false).unwrap();
        let overlay = PreparedOverlay {
            kind: RecapOverlayKind::ClosingFlash,
            path: PathBuf::from("C:/teaser/recap-flash-frame.png"),
            sha256: "d".repeat(64),
            width: 1920,
            height: 1080,
        };
        let composition = build_recap_composition(
            &source,
            &workspace,
            &config,
            &frames,
            &storyboard,
            &BTreeMap::new(),
            Some(&overlay),
        )
        .unwrap();

        assert!(composition.audio_clips.is_empty());
        assert_eq!(
            composition.image_clips.len(),
            4,
            "three cards plus the flash"
        );
        assert!(
            !composition
                .tracks
                .iter()
                .any(|track| track.track_id == RECAP_SFX_TRACK)
        );
        let flash = composition
            .image_clips
            .iter()
            .find(|clip| clip.asset_id == "recap-flash-frame")
            .expect("the flash layer is on the top track");
        assert_eq!(flash.track_id, recap_track_id(storyboard.track_count - 1));
        assert_eq!(composition.validate(), Ok(()));
    }

    #[test]
    fn missing_frames_stop_the_recipe_before_any_render() {
        let workspace = fixture_workspace();
        let frames = planned(3, 1_000_000);
        let source = source_composition();
        let config = config(RecapStyle::FlashZapping, false);
        let storyboard =
            storyboard_recap(config.style, &frames, source.width, source.height, false).unwrap();
        let mut broken = storyboard.clone();
        broken.cells[0].shot_index = 42;
        let error = build_recap_composition(
            &source,
            &workspace,
            &config,
            &frames,
            &broken,
            &BTreeMap::new(),
            None,
        )
        .unwrap_err();
        assert!(error.contains("aucune image"), "{error}");
    }

    #[test]
    fn waypoints_collapsing_on_one_frame_keep_the_final_value() {
        let mut composition = source_composition();
        composition.image_clips.push(ImageClip {
            clip_id: "tiny".to_owned(),
            asset_id: "tiny-asset".to_owned(),
            track_id: composition.tracks[0].track_id.clone(),
            start_us: 0,
            duration_us: 3_000,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
        let pending = [1.0, 2.0, 3.0]
            .into_iter()
            .map(|value| PendingKey {
                clip_id: "tiny".to_owned(),
                property: AnimationProperty::ScaleX,
                offset_us: 0,
                value,
                easing: KeyframeInterpolation::Linear,
            })
            .collect::<Vec<_>>();
        commit_keyframes(&mut composition, &pending).unwrap();

        let scales = composition
            .keyframes
            .iter()
            .filter(|key| key.property == AnimationProperty::ScaleX)
            .collect::<Vec<_>>();
        assert_eq!(scales.len(), 1, "one frame holds one value per property");
        assert_eq!(scales[0].value, 3.0, "the last waypoint wins");
    }

    #[test]
    fn teaser_range_is_snapped_to_whole_frames() {
        let composition = source_composition();
        assert_eq!(
            align_recap_range(&composition, 3_000_000).unwrap(),
            (0, 3_000_000)
        );
        assert_eq!(
            align_recap_range(&composition, 2_999_999).unwrap(),
            (0, 3_000_000)
        );
        assert_eq!(align_recap_range(&composition, 1).unwrap(), (0, 33_333));
    }

    #[test]
    fn perforation_overlay_is_drawn_around_the_visible_band() {
        let directory = TempDir::new("recap-overlay");
        let path = write_filmstrip_overlay_png(&directory.path, 64, 64, 0.5).unwrap();
        let image = image::open(&path).unwrap().to_rgba8();
        assert_eq!((image.width(), image.height()), (64, 64));
        assert_eq!(
            image.get_pixel(32, 32).0[3],
            0,
            "the band stays transparent"
        );
        assert_eq!(image.get_pixel(32, 2).0[3], 255, "the border is opaque");
        // 64×64 avec une bande de 16 px : trou de 2 px sur une passe de 5 px, centré sur la ligne.
        assert_eq!(
            image.get_pixel(1, 6).0,
            [226, 224, 214, 235],
            "le premier trou de la passe est percé"
        );
        assert_eq!(
            image.get_pixel(6, 6).0,
            [226, 224, 214, 235],
            "les trous se répètent à la même passe"
        );
        assert_eq!(
            image.get_pixel(3, 6).0,
            [9, 9, 11, 255],
            "entre deux trous, la pellicule reste opaque"
        );

        let flash = write_flash_overlay_png(&directory.path, 1920, 1080).unwrap();
        let flash = image::open(flash).unwrap().to_rgba8();
        assert!(
            flash.width() <= 32 && flash.height() <= 32,
            "stays a tiny tile"
        );
        assert_eq!(flash.get_pixel(1, 1).0, [255, 255, 255, 255]);
    }
}
