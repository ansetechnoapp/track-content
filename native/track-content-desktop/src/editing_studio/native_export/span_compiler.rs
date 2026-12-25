//! Découpe une composition en segments de rendu alignés sur la grille d'images.
//!
//! Chaque segment reçoit la voie la moins coûteuse qui donne la même image que l'aperçu :
//! classe A, un plan seul ; classe B, un plan de FFmpeg sous des calques peints par la page ;
//! classe C, l'image complète peinte par la page.
use super::super::composition::{
    CanvasBackgroundMode, Composition, CompositionBlendMode, CompositionClipEffectKind,
    MediaFitMode, parse_color,
};
use super::super::creative_system::{MotionAnchorKind, MotionElement};
use super::super::stage_director::{StageActionKind, StageFocusMode};
use super::super::visual_fx_ir::{MIN_TRANSITION_DURATION_US, evaluate_effective_grade_at_time};
use super::color_lut::{ColorStep, color_steps};
use std::collections::{BTreeSet, HashSet};

/// Couleur de la scène quand aucun plan ne la couvre (`STAGE_BACKGROUND` côté page).
pub const STAGE_BACKGROUND: [u8; 3] = [0x0d, 0x0f, 0x14];
/// Un plan nu plus court rejoint le segment B voisin au lieu de coûter un encodage de plus.
const MIN_DIRECT_SECONDS: u32 = 3;
const MAX_FFMPEG_SECONDS: u32 = 30;
const MAX_COMPOSITE_SECONDS: u32 = 8;

/// Grille d'images rationnelle. Même arrondi que `frameTimeUs` dans la page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameGrid {
    pub fps_num: u32,
    pub fps_den: u32,
}

impl FrameGrid {
    pub fn of(composition: &Composition) -> Self {
        Self {
            fps_num: composition.fps_num.max(1),
            fps_den: composition.fps_den.max(1),
        }
    }

    /// Première microseconde entière de l'image.
    pub fn time_us(self, frame: u32) -> i64 {
        let ticks = i128::from(frame) * 1_000_000 * i128::from(self.fps_den);
        let rate = i128::from(self.fps_num);
        ((ticks + rate - 1) / rate) as i64
    }

    /// Première image dont l'instant n'est pas antérieur à `time_us`.
    pub fn first_frame_at(self, time_us: i64) -> u32 {
        if time_us <= 0 {
            return 0;
        }
        let ticks = i128::from(time_us - 1) * i128::from(self.fps_num);
        (ticks / (1_000_000 * i128::from(self.fps_den)) + 1).min(i128::from(u32::MAX)) as u32
    }

    pub fn seconds(self, frames: u32) -> f64 {
        f64::from(frames) * f64::from(self.fps_den) / f64::from(self.fps_num)
    }

    fn frames_in(self, seconds: u32) -> u32 {
        (seconds * self.fps_num).div_ceil(self.fps_den).max(1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanClass {
    /// Un plan plein cadre, sans calque ni retouche.
    ClassA,
    /// Un plan ou un fond uni dans FFmpeg, plus des calques transparents.
    ClassB,
    /// Image complète peinte par la page.
    ClassC,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SpanBase {
    Color,
    Media {
        clip_id: String,
        /// Fond visible autour d'un plan qui ne remplit pas l'image.
        background: Background,
        steps: Vec<ColorStep>,
    },
    Scene,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Background {
    Covered,
    Solid([u8; 3]),
    Blur,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExportSpan {
    pub class: SpanClass,
    pub base: SpanBase,
    pub start_frame: u32,
    pub end_frame: u32,
    pub has_overlay: bool,
    /// Éléments entièrement cachés par un plan opaque : absents du rendu et de sa signature.
    pub hidden: BTreeSet<String>,
}

impl ExportSpan {
    pub fn frames(&self) -> u32 {
        self.end_frame - self.start_frame
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpanPlan {
    pub spans: Vec<ExportSpan>,
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub total_frames: u32,
}

/// Élément posé sur la chronologie, réduit à ce que le découpage regarde.
struct Item<'a> {
    id: &'a str,
    track: usize,
    start_us: i64,
    end_us: i64,
}

struct Compiler<'a> {
    composition: &'a Composition,
    opaque_assets: &'a HashSet<String>,
    media: Vec<(Item<'a>, &'a str, bool)>,
    overlays: Vec<Item<'a>>,
    elements: Vec<(i64, i64)>,
    transitions: Vec<(i64, i64, &'a str, &'a str)>,
}

/// Fenêtre d'un élément créatif, une fois son ancre résolue. `None` si l'ancre n'existe plus.
pub fn motion_element_window(composition: &Composition, element: &MotionElement) -> Option<(i64, i64)> {
    let anchor = &element.anchor;
    let passages = &composition.text_audio.passages;
    let (start, end) = match anchor.kind {
        MotionAnchorKind::Time => (anchor.start_us?, anchor.end_us?),
        MotionAnchorKind::Clip => {
            let id = anchor.clip_id.as_deref()?;
            let (start, duration) = composition
                .clip_timing_on_track(id)
                .map(|(start, duration, _)| (start, duration))
                .or_else(|| {
                    let quiz = composition.quiz_clips.iter().find(|clip| clip.clip_id == id)?;
                    Some((quiz.start_us, quiz.duration_us))
                })?;
            (start, start.saturating_add(duration))
        }
        MotionAnchorKind::Passage => {
            let id = anchor.passage_id.as_deref()?;
            let passage = passages.iter().find(|passage| passage.passage_id == id)?;
            (passage.start_us, passage.end_us)
        }
        MotionAnchorKind::Token => {
            let id = anchor.token_id.as_deref()?;
            let token = passages
                .iter()
                .flat_map(|passage| &passage.tokens)
                .find(|token| token.token_id == id)?;
            (token.start_us, token.end_us)
        }
    };
    Some((
        start.saturating_add(anchor.offset_us),
        end.saturating_add(anchor.offset_us),
    ))
}

/// Fenêtre d'une transition, centrée sur la coupe.
fn transition_window(cut_us: i64, duration_us: i64) -> (i64, i64) {
    let duration = duration_us.max(MIN_TRANSITION_DURATION_US);
    let start = cut_us - duration / 2;
    (start, start + duration)
}

impl<'a> Compiler<'a> {
    fn new(composition: &'a Composition, opaque_assets: &'a HashSet<String>) -> Self {
        let item = |id: &'a str, track_id: &str, start_us: i64, duration_us: i64| {
            let track = composition.track_index(track_id)?;
            (composition.tracks[track].visible
                && !composition.clip_is_disabled(id)
                && duration_us > 0)
                .then_some(Item {
                    id,
                    track,
                    start_us,
                    end_us: start_us.saturating_add(duration_us),
                })
        };
        let videos = composition.video_clips.iter().filter_map(|clip| {
            let found = item(&clip.clip_id, &clip.track_id, clip.start_us, clip.duration_us)?;
            Some((found, clip.asset_id.as_str(), true))
        });
        let images = composition.image_clips.iter().filter_map(|clip| {
            let found = item(&clip.clip_id, &clip.track_id, clip.start_us, clip.duration_us)?;
            Some((found, clip.asset_id.as_str(), false))
        });
        let mut media: Vec<_> = videos
            .chain(images)
            .filter(|(_, asset_id, _)| composition.asset(asset_id).is_some())
            .collect();
        // Du fond vers l'avant : la première piste de la liste est la plus haute.
        media.sort_by_key(|(found, _, _)| std::cmp::Reverse(found.track));
        let texts = composition.text_clips.iter();
        let overlays = texts
            .filter_map(|clip| item(&clip.clip_id, &clip.track_id, clip.start_us, clip.duration_us))
            .chain(composition.graphic_clips.iter().filter_map(|clip| {
                item(&clip.clip_id, &clip.track_id, clip.start_us, clip.duration_us)
            }))
            .chain(composition.quiz_clips.iter().filter_map(|clip| {
                item(&clip.clip_id, &clip.track_id, clip.start_us, clip.duration_us)
            }))
            .chain(composition.image_sequencers.iter().filter_map(|clip| {
                item(&clip.instance_id, &clip.track_id, clip.start_us, clip.duration_us)
            }))
            .collect();
        let elements = composition
            .text_audio
            .motion_elements
            .iter()
            .filter_map(|element| motion_element_window(composition, element))
            .collect();
        let end_of = |id: &str| {
            let video = composition.video_clips.iter().find(|clip| clip.clip_id == id);
            video.map(|clip| clip.start_us + clip.duration_us).or_else(|| {
                let image = composition.image_clips.iter().find(|clip| clip.clip_id == id)?;
                Some(image.start_us + image.duration_us)
            })
        };
        let transitions = composition
            .clip_transitions
            .iter()
            .filter_map(|transition| {
                end_of(&transition.to_clip_id)?;
                let cut = end_of(&transition.from_clip_id)?;
                let (start, end) = transition_window(cut, transition.duration_us);
                Some((
                    start,
                    end,
                    transition.from_clip_id.as_str(),
                    transition.to_clip_id.as_str(),
                ))
            })
            .collect();
        Self {
            composition,
            opaque_assets,
            media,
            overlays,
            elements,
            transitions,
        }
    }

    /// Tous les instants où l'état d'un segment peut changer.
    fn boundaries(&self) -> Vec<i64> {
        let comp = self.composition;
        let mut cuts = Vec::new();
        for item in self.media.iter().map(|(item, _, _)| item).chain(&self.overlays) {
            cuts.extend([item.start_us, item.end_us]);
        }
        for (start, end) in &self.elements {
            cuts.extend([*start, *end]);
        }
        for (start, end, _, _) in &self.transitions {
            cuts.extend([*start, *end]);
        }
        for layer in comp.adjustment_layers.iter().filter(|layer| layer.enabled) {
            cuts.extend([layer.start_us, layer.start_us + layer.duration_us]);
        }
        for action in &comp.stage_actions {
            // La page inclut encore la dernière microseconde d'une action.
            cuts.extend([action.start_us, action.start_us + action.duration_us + 1]);
        }
        cuts
    }

    fn has_keyframes(&self, clip_id: &str) -> bool {
        let comp = self.composition;
        let animated = |id: &str| comp.keyframes.iter().any(|key| key.clip_id == id);
        animated(clip_id)
            || comp.transform_groups.iter().any(|group| {
                group.member_clip_ids.iter().any(|id| id == clip_id) && animated(&group.group_id)
            })
    }

    fn stage_moves(&self, clip_id: &str, time_us: i64) -> bool {
        let comp = self.composition;
        let camera = &comp.stage_camera;
        let blurred = !matches!(camera.focus_mode, StageFocusMode::AllSharp) && camera.aperture > 0.001;
        if !camera.keyframes.is_empty() || blurred {
            return true;
        }
        comp.stage_actions.iter().any(|action| {
            let end = action.start_us + action.duration_us;
            action.target_clip_id == clip_id
                && match action.kind {
                    StageActionKind::RiseIn
                    | StageActionKind::SlideLeft
                    | StageActionKind::SlideRight
                    | StageActionKind::DropIn
                    | StageActionKind::ScalePop => time_us <= end,
                    StageActionKind::ZoomPush => time_us >= action.start_us,
                    StageActionKind::FloatIdle
                    | StageActionKind::HeadTilt
                    | StageActionKind::Breathing
                    | StageActionKind::SubtleNod
                    | StageActionKind::LeanIn => (action.start_us..=end).contains(&time_us),
                }
        })
    }

    fn blends(&self, clip_id: &str) -> bool {
        self.composition
            .clip_blend_modes
            .get(clip_id)
            .is_some_and(|mode| *mode != CompositionBlendMode::Normal)
    }

    /// Vrai si FFmpeg sait dessiner ce plan exactement comme la page.
    fn is_plain(&self, clip_id: &str, time_us: i64) -> bool {
        let comp = self.composition;
        !self.has_keyframes(clip_id)
            && !self.stage_moves(clip_id, time_us)
            && !self.blends(clip_id)
            && !comp.clip_masks.contains_key(clip_id)
            && !comp.clip_effects.get(clip_id).into_iter().flatten().any(|effect| {
                effect.enabled
                    && matches!(
                        effect.kind,
                        CompositionClipEffectKind::GaussianBlur
                            | CompositionClipEffectKind::DropShadow
                            | CompositionClipEffectKind::Glow
                    )
            })
    }

    /// Vrai si le plan remplit toute l'image, au pixel près.
    fn fills_canvas(&self, clip_id: &str, asset_id: &str) -> bool {
        let comp = self.composition;
        if comp.media_fit_mode(clip_id) == MediaFitMode::Cover {
            return true;
        }
        let Some(asset) = comp.asset(asset_id).filter(|asset| asset.width > 0 && asset.height > 0)
        else {
            return false;
        };
        let (width, height) = (f64::from(asset.width), f64::from(asset.height));
        let (canvas_w, canvas_h) = (f64::from(comp.width), f64::from(comp.height));
        let scale = (canvas_w / width).min(canvas_h / height);
        canvas_w - width * scale < 1.0 && canvas_h - height * scale < 1.0
    }

    /// Un texte « derrière les personnages » change l'ordre des calques.
    fn reorders_depth(&self, active: &[&Item]) -> bool {
        let meta = &self.composition.clip_stage_meta;
        active.iter().any(|item| meta.get(item.id).is_some_and(|entry| entry.behind_characters))
    }

    fn describe(&self, time_us: i64) -> (SpanClass, SpanBase, bool, BTreeSet<String>) {
        let comp = self.composition;
        let now = |start: i64, end: i64| (start..end).contains(&time_us);
        let scene = || (SpanClass::ClassC, SpanBase::Scene, true, BTreeSet::new());

        let mut media: Vec<_> = self
            .media
            .iter()
            .filter(|(item, _, _)| now(item.start_us, item.end_us))
            .collect();
        let mut overlays: Vec<&Item> = self
            .overlays
            .iter()
            .filter(|item| now(item.start_us, item.end_us))
            .collect();
        let known = |id: &str| self.media.iter().any(|(item, _, _)| item.id == id);
        if self
            .transitions
            .iter()
            .any(|(start, end, from, to)| now(*start, *end) && (known(from) || known(to)))
        {
            return scene();
        }
        let active: Vec<&Item> =
            media.iter().map(|(item, _, _)| item).chain(overlays.iter().copied()).collect();
        let world = comp.stage_world.as_ref();
        let lit = comp.stage_lights.iter().any(|light| light.enabled)
            || world.is_some_and(|world| world.grain > 0.0);
        if lit
            || self.reorders_depth(&active)
            || active.iter().any(|item| self.blends(item.id))
        {
            return scene();
        }

        // Le plan opaque le plus haut rend inutile tout ce qui se trouve dessous.
        let mut hidden = BTreeSet::new();
        let cover = media.iter().rposition(|(item, asset_id, _)| {
            self.opaque_assets.contains(*asset_id)
                && self.is_plain(item.id, time_us)
                && self.fills_canvas(item.id, asset_id)
        });
        if let Some(index) = cover {
            let depth = media[index].0.track;
            hidden.extend(media.drain(..index).map(|(item, _, _)| item.id.to_owned()));
            overlays.retain(|item| {
                let visible = item.track <= depth;
                if !visible {
                    hidden.insert(item.id.to_owned());
                }
                visible
            });
        }

        let veil = world.is_some_and(|world| world.vignette > 0.0);
        let elements = self.elements.iter().any(|(start, end)| now(*start, *end));
        let overlay = veil || elements || !overlays.is_empty();
        let Some((bottom, rest)) = media.split_first() else {
            return (SpanClass::ClassB, SpanBase::Color, overlay || world.is_some(), hidden);
        };
        let (item, asset_id, _) = bottom;
        let clip_id = item.id;
        let covered = cover.is_some();
        let primary = media.last().map_or(clip_id, |(top, _, _)| top.id);
        let mode = comp.canvas_background_mode(primary);
        let variations = comp.clip_visual_variations(clip_id);
        let zooms = variations.slow_zoom || variations.reframe_crop;
        let needs_scene = rest.iter().any(|(_, _, is_video)| *is_video)
            || !self.opaque_assets.contains(*asset_id)
            || !self.is_plain(clip_id, time_us)
            || (!covered
                && (world.is_some()
                    || overlays.iter().any(|overlay| overlay.track > item.track)
                    || (primary != clip_id && mode != CanvasBackgroundMode::None)
                    || (zooms && mode == CanvasBackgroundMode::Blur)));
        if needs_scene {
            return (SpanClass::ClassC, SpanBase::Scene, true, hidden);
        }

        let background = match mode {
            _ if covered => Background::Covered,
            CanvasBackgroundMode::None => Background::Solid(STAGE_BACKGROUND),
            CanvasBackgroundMode::Blur => Background::Blur,
            CanvasBackgroundMode::SolidColor => Background::Solid(
                parse_color(comp.canvas_background_color(clip_id)).unwrap_or(STAGE_BACKGROUND),
            ),
        };
        let vignette = comp.clip_effects.get(clip_id).into_iter().flatten().any(|effect| {
            effect.enabled && effect.kind == CompositionClipEffectKind::Vignette
        }) || evaluate_effective_grade_at_time(comp, clip_id, time_us)
            .is_some_and(|grade| grade.vignette > 1e-4);
        let steps = color_steps(comp, clip_id, time_us);
        let has_overlay = overlay || vignette || !rest.is_empty();
        let untouched = covered && steps.is_empty() && !zooms && !variations.flip_horizontal;
        let class = if untouched && !has_overlay {
            SpanClass::ClassA
        } else {
            SpanClass::ClassB
        };
        let base = SpanBase::Media {
            clip_id: clip_id.to_owned(),
            background,
            steps,
        };
        (class, base, has_overlay, hidden)
    }
}

/// Vrai si `next` peut prolonger `span` sans changer de voie de rendu.
fn continues(span: &ExportSpan, next: &ExportSpan, grid: FrameGrid) -> bool {
    // Sous un même plan opaque, un élément caché le reste ; dans une scène complète, le plan qui
    // le cache peut changer : on ne réunit alors que des intervalles qui cachent les mêmes.
    if span.base != next.base || (span.base == SpanBase::Scene && span.hidden != next.hidden) {
        return false;
    }
    if span.class == next.class {
        return true;
    }
    let short = |entry: &ExportSpan| {
        entry.class != SpanClass::ClassA || entry.frames() < grid.frames_in(MIN_DIRECT_SECONDS)
    };
    short(span) && short(next)
}

/// Borne la durée d'un segment : une retouche ne recalcule que le morceau touché.
fn split(span: ExportSpan, grid: FrameGrid) -> impl Iterator<Item = ExportSpan> {
    let limit = grid.frames_in(match span.class {
        SpanClass::ClassC => MAX_COMPOSITE_SECONDS,
        SpanClass::ClassA | SpanClass::ClassB => MAX_FFMPEG_SECONDS,
    });
    let pieces = span.frames().div_ceil(limit);
    (0..pieces).map(move |index| ExportSpan {
        start_frame: span.start_frame + index * limit,
        end_frame: (span.start_frame + (index + 1) * limit).min(span.end_frame),
        ..span.clone()
    })
}

/// Compile la plage demandée. `opaque_assets` liste les médias sans aucune transparence.
pub fn compile_span_plan(
    composition: &Composition,
    range_us: Option<(i64, i64)>,
    opaque_assets: &HashSet<String>,
) -> Result<SpanPlan, String> {
    let grid = FrameGrid::of(composition);
    let (start_us, end_us) = range_us.unwrap_or((0, composition.duration_us()));
    let first = grid.first_frame_at(start_us);
    let last = grid.first_frame_at(end_us);
    if last <= first {
        return Err("La plage à exporter ne contient aucune image.".into());
    }
    let compiler = Compiler::new(composition, opaque_assets);
    let mut cuts: Vec<u32> = compiler
        .boundaries()
        .into_iter()
        .map(|time_us| grid.first_frame_at(time_us))
        .filter(|frame| *frame > first && *frame < last)
        .chain([first, last])
        .collect();
    cuts.sort_unstable();
    cuts.dedup();

    let mut spans: Vec<ExportSpan> = Vec::new();
    for pair in cuts.windows(2) {
        let (class, base, has_overlay, hidden) = compiler.describe(grid.time_us(pair[0]));
        let next = ExportSpan {
            class,
            base,
            start_frame: pair[0],
            end_frame: pair[1],
            has_overlay,
            hidden,
        };
        match spans.last_mut() {
            Some(span) if continues(span, &next, grid) => {
                if next.class == SpanClass::ClassB {
                    span.class = SpanClass::ClassB;
                }
                span.end_frame = next.end_frame;
                span.has_overlay |= next.has_overlay;
                span.hidden.extend(next.hidden);
            }
            _ => spans.push(next),
        }
    }
    let spans = spans.into_iter().flat_map(|span| split(span, grid)).collect();
    Ok(SpanPlan {
        spans,
        width: composition.width,
        height: composition.height,
        fps_num: grid.fps_num,
        fps_den: grid.fps_den,
        total_frames: last - first,
    })
}

#[cfg(test)]
#[path = "span_compiler_tests.rs"]
mod tests;
