//! Planches à l'aveugle : les vraies images de la timeline, un code, aucun texte de la voix.

use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage, imageops};

use super::RepresentationMode as Mode;
use super::observation::TileRef;
use crate::editing_studio::preview_capture::{
    CONTACT_LABEL_H, overlay_caption_bar, rasterize_visible_live_scenes, render_frame_at,
};
use crate::editing_studio::{Composition, ScriptVisualDocument};
use crate::text_normalize::normalize_text;

/// Une vignette = jusqu'à quatre moments de la phrase, deux par ligne.
const VIEW_W: u32 = 560;
const VIEWS_PER_ROW: u32 = 2;
const TILE_W: u32 = VIEW_W * VIEWS_PER_ROW + GUTTER;
const BACKGROUND: Rgba<u8> = Rgba([11, 14, 20, 255]);
const COLUMNS: usize = 2;
pub const TILES_PER_PAGE: usize = 6;
const GUTTER: u32 = 8;

pub struct BlindTile {
    pub code: String,
    pub image: RgbaImage,
}

pub fn is_caption_track(name: &str) -> bool {
    let name = normalize_text(name);
    ["script", "sous titre", "caption", "subtitle", "legende"]
        .iter()
        .any(|word| name.contains(word))
}

/// Retire les sous-titres et les textes qui récitent la voix : ils souffleraient la réponse.
fn without_voice_text(document: &ScriptVisualDocument, composition: &Composition) -> Composition {
    let mut silent = composition.clone();
    let caption_tracks: Vec<String> = composition
        .tracks
        .iter()
        .filter(|track| is_caption_track(&track.name))
        .map(|track| track.track_id.clone())
        .collect();
    silent.text_clips.retain(|clip| {
        let text = normalize_text(&clip.text);
        let recites = document.passages.iter().any(|passage| {
            passage.start_us.is_some_and(|start| start < clip.start_us + clip.duration_us)
                && passage.end_us.is_some_and(|end| clip.start_us < end)
                && !matches!(passage.contract.mode, Mode::Typography | Mode::DataDiagram)
                && normalize_text(&passage.text).contains(&text)
        });
        !caption_tracks.contains(&clip.track_id) && !recites
    });
    silent
}

pub fn render_tiles(
    document: &ScriptVisualDocument,
    composition: &Composition,
    tiles: &[TileRef],
) -> Vec<BlindTile> {
    let silent = without_voice_text(document, composition);
    let ratio = f64::from(composition.height.max(1)) / f64::from(composition.width.max(1));
    let height = (f64::from(VIEW_W) * ratio).round() as u32;
    let times: Vec<i64> = tiles.iter().flat_map(|tile| tile.views_us.iter().copied()).collect();
    let live = rasterize_visible_live_scenes(&silent, &times);
    let workers = std::thread::available_parallelism().map_or(4, usize::from);
    let chunk = tiles.len().div_ceil(workers).max(1);
    std::thread::scope(|scope| {
        let jobs: Vec<_> = tiles
            .chunks(chunk)
            .map(|part| {
                let (silent, live) = (&silent, &live);
                scope.spawn(move || {
                    part.iter()
                        .map(|tile| BlindTile {
                            code: tile.code.clone(),
                            image: grid(tile.views_us.iter().map(|&at_us| {
                                render_frame_at(silent, at_us, VIEW_W, height, &live.frames).0
                            }), height),
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        jobs.into_iter()
            .flat_map(|job| job.join().unwrap_or_default())
            .collect()
    })
}

/// Range les moments d'une phrase deux par deux, dans l'ordre de lecture.
fn grid(views: impl Iterator<Item = RgbaImage>, height: u32) -> RgbaImage {
    let views: Vec<RgbaImage> = views.collect();
    let rows = (views.len() as u32).div_ceil(VIEWS_PER_ROW).max(1);
    let mut grid = RgbaImage::from_pixel(TILE_W, rows * (height + GUTTER) - GUTTER, BACKGROUND);
    for (index, view) in (0u32..).zip(&views) {
        let x = index % VIEWS_PER_ROW * (VIEW_W + GUTTER);
        let y = index / VIEWS_PER_ROW * (height + GUTTER);
        imageops::overlay(&mut grid, view, i64::from(x), i64::from(y));
    }
    grid
}

pub fn save_pages(tiles: &[BlindTile], directory: &Path) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(directory)
        .map_err(|e| format!("Dossier des planches impossible à créer : {e}"))?;
    tiles
        .chunks(TILES_PER_PAGE)
        .enumerate()
        .map(|(index, page)| {
            let tile_h = page.iter().map(|tile| tile.image.height()).max().unwrap_or(0);
            let cell_h = tile_h + CONTACT_LABEL_H + GUTTER;
            let columns = COLUMNS as u32;
            let rows = page.len().div_ceil(COLUMNS) as u32;
            let mut canvas = RgbaImage::from_pixel(
                columns * (TILE_W + GUTTER) + GUTTER,
                rows * cell_h + GUTTER,
                BACKGROUND,
            );
            for (position, tile) in page.iter().enumerate() {
                let x = GUTTER + (position % COLUMNS) as u32 * (TILE_W + GUTTER);
                let y = GUTTER + (position / COLUMNS) as u32 * cell_h;
                imageops::overlay(&mut canvas, &tile.image, i64::from(x), i64::from(y));
                overlay_caption_bar(&mut canvas, x, y + tile_h, TILE_W, CONTACT_LABEL_H, &tile.code);
            }
            let path = directory.join(format!("planche-{:02}.png", index + 1));
            canvas
                .save(&path)
                .map_err(|e| format!("Planche impossible à enregistrer : {e}"))?;
            Ok(path)
        })
        .collect()
}
