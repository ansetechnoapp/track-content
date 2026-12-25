//! Graphe FFmpeg d'un plan de fond : cadrage, fond, variations, LUT et calque transparent.
use super::super::composition::{Composition, CompositionAsset, CompositionAssetKind, MediaFitMode};
use super::media_facts::MediaFacts;
use super::span_compiler::{Background, ExportSpan, FrameGrid, STAGE_BACKGROUND, SpanBase};
use std::path::Path;

/// Décodage repris un peu avant l'image voulue : `-ss` seul peut manquer la première.
const SEEK_MARGIN_US: i64 = 500_000;
/// Une image source affichée jusqu'à 2 ms après un instant de la grille compte comme à l'heure :
/// sans cette marge, un arrondi de base de temps la retarderait d'une image entière.
const PRESENTATION_SLACK_US: i64 = 2_000;
/// Étiquettes posées sur les images elles-mêmes : l'encodeur les écrit dans le flux.
const TAG_BT709: &str =
    "setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv,setsar=1";
/// Fin de graphe d'une image venant du RVB, vers le 4:2:0 commun à tous les segments.
/// Conversion YUV → RVB sans perte d'arrondi : le mode rapide de FFmpeg assombrit de 1 à 3 niveaux.
pub const EXACT_SCALE: &str = "flags=bicubic+accurate_rnd+full_chroma_int";
/// Étiquette d'un PNG tiré d'une vidéo : marqué BT.709, un navigateur le convertirait et l'assombrirait.
pub const TAG_SRGB: &str = "setparams=color_primaries=bt709:color_trc=iec61966-2-1";
pub const RGB_TO_MASTER: &str = "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv,setsar=1";

pub struct BaseInput {
    /// Arguments placés avant et y compris `-i`.
    pub args: Vec<String>,
    /// Graphe de `[0:v]` jusqu'à `[base]`.
    pub graph: String,
}

pub fn seconds(time_us: i64) -> String {
    format!("{:.6}", time_us as f64 / 1_000_000.0)
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("0x{r:02x}{g:02x}{b:02x}")
}

fn even(value: f64) -> u32 {
    ((value / 2.0).round() as u32 * 2).max(2)
}

/// Chemin d'un fichier dans une option de filtre : `\` devient `/`, `:` et `'` sont protégés.
pub fn filter_path(path: &Path) -> String {
    let path = crate::runtime_paths::external_process_path(path);
    let text = path.to_string_lossy().replace('\\', "/");
    format!("'{}'", text.replace('\'', r"'\\\''").replace(':', r"\:"))
}

/// Entrée et recadencement d'une vidéo : exactement `frames` images à partir de `first_frame`.
/// La première et la dernière image sont maintenues hors de la source, comme dans l'aperçu.
pub fn video_frames(
    composition: &Composition,
    clip_id: &str,
    path: &str,
    first_frame: u32,
    frames: u32,
) -> (Vec<String>, String) {
    let grid = FrameGrid::of(composition);
    let rate = composition.video_playback_rate(clip_id);
    let clip = composition.video_clips.iter().find(|clip| clip.clip_id == clip_id);
    let (start_us, source_in_us) = clip.map_or((0, 0), |clip| (clip.start_us, clip.source_in_us));
    // Une transition montre le plan entrant avant son début : la source peut ne pas y remonter.
    let source_start = start_us - (source_in_us as f64 / rate).floor() as i64;
    let lead = grid
        .first_frame_at(source_start)
        .saturating_sub(first_frame)
        .min(frames.saturating_sub(1));
    let local = (grid.time_us(first_frame + lead) - start_us) as f64 * rate;
    let wanted = (source_in_us + local.round() as i64).max(0);
    let seek = (wanted - SEEK_MARGIN_US).max(0);
    let span_us = (grid.seconds(frames) * rate * 1_000_000.0).ceil() as i64;
    let args = [
        "-ss",
        &seconds(seek),
        "-t",
        &seconds(wanted - seek + span_us + SEEK_MARGIN_US),
        "-i",
        path,
    ]
    .map(str::to_owned)
    .to_vec();
    let (num, den) = (grid.fps_num, grid.fps_den);
    let graph = format!(
        "[0:v:0]setpts=(PTS-{}/TB)/{rate:.6},fps={num}/{den}:start_time=0:round=up,\
         tpad=start={lead}:start_mode=clone:stop_mode=clone:stop={frames},trim=end_frame={frames},\
         settb={den}/{num},setpts=N",
        seconds(wanted - seek + PRESENTATION_SLACK_US),
    );
    (args, graph)
}

fn still_frames(path: &str, grid: FrameGrid, frames: u32) -> (Vec<String>, String) {
    let (num, den) = (grid.fps_num, grid.fps_den);
    let args = ["-i", path].map(str::to_owned).to_vec();
    (args, format!("loop=loop={frames}:size=1:start=0,settb={den}/{num},setpts=N,trim=end_frame={frames}"))
}

/// Plan de fond uni, pour les textes posés sur la couleur de la scène.
pub fn color_input(size: (u32, u32), grid: FrameGrid, frames: u32) -> BaseInput {
    let (num, den) = (grid.fps_num, grid.fps_den);
    // Une source sans fin peut figer FFmpeg à la fermeture : elle s'arrête une image après la coupe.
    let duration = grid.seconds(frames + 1);
    let source = format!(
        "color=c={}:s={}x{}:r={num}/{den}:d={duration:.6}",
        hex(STAGE_BACKGROUND),
        size.0,
        size.1
    );
    BaseInput {
        args: ["-f", "lavfi", "-i", &source].map(str::to_owned).to_vec(),
        graph: format!("[0:v]format=gbrp,{RGB_TO_MASTER},trim=end_frame={frames}[base]"),
    }
}

/// Graphe complet du plan de fond d'un segment, à la taille de sortie.
pub fn media_input(
    composition: &Composition,
    asset: &CompositionAsset,
    facts: &MediaFacts,
    span: &ExportSpan,
    size: (u32, u32),
    lut: Option<&Path>,
) -> Result<BaseInput, String> {
    let SpanBase::Media { clip_id, background, .. } = &span.base else {
        return Err("Ce segment n’a pas de plan de fond.".into());
    };
    let grid = FrameGrid::of(composition);
    let still = asset.kind == CompositionAssetKind::Image;
    let (args, frames) = if still {
        still_frames(&asset.path, grid, span.frames())
    } else {
        video_frames(composition, clip_id, &asset.path, span.start_frame, span.frames())
    };
    let (width, height) = size;
    let (canvas_w, canvas_h) = (f64::from(width), f64::from(height));
    let (media_w, media_h) = match (facts.width, facts.height) {
        (0, _) | (_, 0) => (f64::from(asset.width.max(2)), f64::from(asset.height.max(2))),
        (w, h) => (f64::from(w), f64::from(h)),
    };
    let covers = composition.media_fit_mode(clip_id) == MediaFitMode::Cover;
    let ratios = (canvas_w / media_w, canvas_h / media_h);
    let scale = if covers { ratios.0.max(ratios.1) } else { ratios.0.min(ratios.1) };
    let (mut fit_w, mut fit_h) = (even(media_w * scale), even(media_h * scale));
    if covers || *background == Background::Covered {
        (fit_w, fit_h) = (fit_w.max(width), fit_h.max(height));
    }

    let matrix = if still { "" } else { &format!(":in_color_matrix={}", facts.color_matrix()) };
    let framed = matches!(background, Background::Solid(_)) && (fit_w, fit_h) != size;
    let rgb = lut.is_some() || framed;
    let mut fit = format!("scale={fit_w}:{fit_h}:{EXACT_SCALE}{matrix}");
    fit.push_str(if rgb {
        ":out_range=pc,format=gbrp"
    } else {
        ":out_color_matrix=bt709:out_range=tv,format=yuv420p"
    });
    if fit_w > width || fit_h > height {
        fit.push_str(&format!(",crop={width}:{height}"));
    }
    if let Some(lut) = lut {
        fit.push_str(&format!(",lut3d=file={}:interp=tetrahedral", filter_path(lut)));
    }
    let variations = composition.clip_visual_variations(clip_id);
    if variations.flip_horizontal {
        fit.push_str(",hflip");
    }
    if let Background::Solid(color) = background
        && framed
    {
        fit.push_str(&format!(",pad={width}:{height}:(ow-iw)/2:(oh-ih)/2:color={}", hex(*color)));
    }
    if rgb {
        fit.push_str(",scale=out_color_matrix=bt709:out_range=tv,format=yuv420p");
    }

    // Une image fixe n'est mise au format qu'une fois, puis répétée.
    let head = if still { format!("[0:v:0]{fit},{frames}") } else { format!("{frames},{fit}") };
    let mut graph = if *background == Background::Blur {
        blurred(&head, size, composition)
    } else {
        head
    };
    if let Some(zoom) = zoom(composition, clip_id, span, size) {
        graph.push_str(&zoom);
    }
    Ok(BaseInput {
        args,
        graph: format!("{graph},{TAG_BT709}[base]"),
    })
}

/// Fond flou de l'aperçu : même plan en « cover » débordant de 16 px, flou 22 px, 65 % de lumière.
fn blurred(head: &str, (width, height): (u32, u32), composition: &Composition) -> String {
    let ratio = f64::from(width) / f64::from(composition.width.max(1));
    let (over_w, over_h) = (even(f64::from(width) + 32.0 * ratio), even(f64::from(height) + 32.0 * ratio));
    // Le flou est calculé au quart de la taille : même résultat visible, seize fois moins de pixels.
    let (small_w, small_h) = (even(f64::from(over_w) / 4.0), even(f64::from(over_h) / 4.0));
    let sigma = 22.0 * ratio / 4.0;
    format!(
        "{head},split[plan][copie];\
         [copie]scale={small_w}:{small_h}:force_original_aspect_ratio=increase:flags=bicubic,\
         crop={small_w}:{small_h},gblur=sigma={sigma:.3},scale={over_w}:{over_h}:flags=bicubic,\
         crop={width}:{height},lutyuv=y=16+(val-16)*0.65:u=128+(val-128)*0.65:v=128+(val-128)*0.65[fond];\
         [fond][plan]overlay=(W-w)/2:(H-h)/2:format=yuv420"
    )
}

/// Recadrage +4 % et zoom lent +8 %, toujours centrés.
///
/// La taille agrandie reste paire : le centre tombe sur un pixel entier et l'image ne tremble pas.
/// Le passage en 4:4:4 permet un décalage impair sans déplacer la couleur.
fn zoom(
    composition: &Composition,
    clip_id: &str,
    span: &ExportSpan,
    (width, height): (u32, u32),
) -> Option<String> {
    let variations = composition.clip_visual_variations(clip_id);
    let crop = if variations.reframe_crop { 1.04 } else { 1.0 };
    let factor = if variations.slow_zoom {
        let (start_us, duration_us) = composition
            .clip_timing_on_track(clip_id)
            .map(|(start, duration, _)| (start, duration))
            .filter(|(_, duration)| *duration > 0)?;
        let grid = FrameGrid::of(composition);
        let origin = (grid.time_us(span.start_frame) - start_us) as f64 / duration_us as f64;
        let step = grid.seconds(1) * 1_000_000.0 / duration_us as f64;
        format!("{crop}*(1+0.08*clip({origin:.9}+n*{step:.12},0,1))")
    } else if variations.reframe_crop {
        format!("{crop}")
    } else {
        return None;
    };
    Some(format!(
        ",format=yuv444p,split[dessous][plein];\
         [plein]scale=w='2*round({}*{factor})':h='2*round({}*{factor})':eval=frame:flags=bicubic[zoom];\
         [dessous][zoom]overlay=(W-w)/2:(H-h)/2:format=yuv444:eval=frame,\
         scale=in_color_matrix=bt709:out_color_matrix=bt709,format=yuv420p",
        width / 2,
        height / 2,
    ))
}

#[cfg(test)]
mod tests {
    use super::super::super::composition::{ClipVisualVariations, VideoClip};
    use super::super::span_compiler::SpanClass;
    use super::*;
    use std::collections::BTreeSet;

    fn fixture(size: (u32, u32)) -> (Composition, CompositionAsset, MediaFacts) {
        let mut composition = Composition::blank("projet", "Plan");
        composition.video_clips.push(VideoClip {
            clip_id: "plan".into(),
            asset_id: "media".into(),
            track_id: composition.tracks[0].track_id.clone(),
            start_us: 1_000_000,
            source_in_us: 4_000_000,
            duration_us: 10_000_000,
        });
        let asset: CompositionAsset = serde_json::from_value(serde_json::json!({
            "asset_id": "media", "kind": "video", "name": "m", "path": "C:/m.mp4",
            "sha256": "", "duration_us": 60_000_000, "width": size.0, "height": size.1
        }))
        .unwrap();
        let facts = MediaFacts { width: size.0, height: size.1, ..MediaFacts::default() };
        (composition, asset, facts)
    }

    fn span(background: Background) -> ExportSpan {
        ExportSpan {
            class: SpanClass::ClassB,
            base: SpanBase::Media { clip_id: "plan".into(), background, steps: Vec::new() },
            start_frame: 60,
            end_frame: 120,
            has_overlay: false,
            hidden: BTreeSet::new(),
        }
    }

    #[test]
    fn the_source_position_follows_offset_and_speed() {
        let (mut composition, asset, facts) = fixture((1920, 1080));
        composition.video_playback_rates.insert("plan".into(), 2.0);
        let base = media_input(&composition, &asset, &facts, &span(Background::Covered), (1920, 1080), None)
            .unwrap();
        // Image 60 = 2 s, soit 1 s de clip, donc 4 + 2 = 6 s dans la source.
        assert_eq!(base.args[..2], ["-ss", "5.500000"]);
        assert!(base.graph.contains("setpts=(PTS-0.502000/TB)/2.000000"), "{}", base.graph);
        assert!(base.graph.contains("trim=end_frame=60"));
        assert!(!base.graph.contains(",pad=") && !base.graph.contains("crop="), "{}", base.graph);
        assert!(base.graph.ends_with(&format!("{TAG_BT709}[base]")));
    }

    #[test]
    fn an_incoming_shot_holds_its_first_image_before_the_cut() {
        let (mut composition, ..) = fixture((1920, 1080));
        composition.video_clips[0].source_in_us = 100_000;
        // Le clip commence à l'image 30 ; sa source ne remonte qu'à l'image 27.
        let (args, graph) = video_frames(&composition, "plan", "C:/m.mp4", 15, 30);
        assert_eq!(args[1], "0.000000");
        assert!(graph.contains("tpad=start=12:start_mode=clone"), "{graph}");
    }

    #[test]
    fn letterbox_uses_the_stage_color_and_cover_crops() {
        let (mut composition, asset, facts) = fixture((1080, 1920));
        let solid = span(Background::Solid(STAGE_BACKGROUND));
        let base = media_input(&composition, &asset, &facts, &solid, (1920, 1080), None).unwrap();
        assert!(base.graph.contains("scale=608:1080"), "{}", base.graph);
        assert!(base.graph.contains("pad=1920:1080:(ow-iw)/2:(oh-ih)/2:color=0x0d0f14"));
        composition.video_fit_modes.insert("plan".into(), MediaFitMode::Cover);
        let base = media_input(&composition, &asset, &facts, &span(Background::Covered), (1920, 1080), None)
            .unwrap();
        assert!(base.graph.contains("scale=1920:3414") && base.graph.contains("crop=1920:1080"));
    }

    #[test]
    fn blur_flip_zoom_and_lut_are_all_present() {
        let (mut composition, asset, facts) = fixture((1080, 1920));
        composition.clip_visual_variations.insert(
            "plan".into(),
            ClipVisualVariations { flip_horizontal: true, slow_zoom: true, ..Default::default() },
        );
        let lut = Path::new(r"C:\Temp\a.cube");
        let base =
            media_input(&composition, &asset, &facts, &span(Background::Blur), (1920, 1080), Some(lut))
                .unwrap();
        for part in ["gblur=", "hflip", "lut3d=file='C\\:/Temp/a.cube'", "eval=frame", "0.65"] {
            assert!(base.graph.contains(part), "{part} absent de {}", base.graph);
        }
    }
}
