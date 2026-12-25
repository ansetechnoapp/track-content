/**
 * Balisage déterministe des calques DOM, en pixels natifs `comp.width × comp.height`.
 * L’aperçu et l’export posent exactement ces nœuds ; aucun des deux ne redessine un calque à sa façon.
 */
import type { ExtendedComposition, TextTreatmentEntry } from '../studio/studioTypes';
import type { CodeMotionSpec, CompositionClipMask, GraphicClip, TextClip, TextClipBoxStyle, VectorRigSpec } from '../types';
import {
  computeClipEffectsStyle,
  computeOverlayLayerStyle,
  fitModeForClip,
  trackZIndex,
  type AdjustTransform,
} from './layerStyles';
import {
  animatedTextMarkup,
  flagPattern,
  imageSequencerMarkup,
  isMotionPattern,
  motionAnimatedText,
  motionPatternMarkup,
  quizClipMarkup,
  sequencerSlotAt,
  textAnimationState,
  type AssetUrl,
} from './quizAndPatterns';
import { motionElementNode } from './motionElements';
import { evaluateAnimatedProperty } from './stageEval';
import { STAGE_FONT } from './stageTheme';
import { stageBackdropMarkup, stageLightsMarkup } from './stageWorld';
import { escapeXmlAttr, renderVectorRigToSvgMarkup } from './vectorRig';

/** Teinte fixe : la suivre au thème ferait diverger l’aperçu clair et le MP4. */
const VIGNETTE_EDGE = 'rgba(0,0,0,0.84)';

export interface StageNode {
  key: string;
  clipId: string | null;
  kind: 'text' | 'graphic' | 'quiz' | 'sequencer' | 'motion' | 'decor';
  className: string;
  style: string;
  html: string;
  /** Contenu isolé (widget HTML) dont les animations CSS sont calées sur `clock`. */
  widget?: { html: string; css: string };
  codeMotion?: { spec: CodeMotionSpec; params: Record<string, unknown>; timeUs: number; durationUs: number };
  /** Instant local, présent seulement si le nœud change sans que son balisage change. */
  clock?: string;
}

export interface DescribeOptions {
  assetUrl: AssetUrl;
  soloTrackIds?: ReadonlySet<string>;
  adjust?: AdjustTransform;
  maskOverride?: { clipId: string; mask: CompositionClipMask } | null;
  rigOverride?: { clipId: string; rig: VectorRigSpec } | null;
  anchorOverride?: (clipId: string) => { xPercent?: number; yPercent?: number } | null;
  hiddenClipId?: string | null;
}

export function boxStyleCss(box: TextClipBoxStyle | null | undefined): string {
  if (!box) return '';
  const parts: string[] = [];
  if (box.background_color_hex) parts.push(`background:${box.background_color_hex};`);
  if (box.border_color_hex) parts.push(`border:${box.border_width_px ?? 2}px solid ${box.border_color_hex};`);
  if (box.corner_radius_px != null) parts.push(`border-radius:${box.corner_radius_px}px;`);
  if (box.padding_x_px != null || box.padding_y_px != null) {
    parts.push(`padding:${box.padding_y_px ?? 6}px ${box.padding_x_px ?? 12}px;`);
  }
  if (box.width_percent != null) parts.push(`width:${box.width_percent}%;`);
  if (box.height_percent != null) parts.push(`min-height:${box.height_percent}%;`);
  return parts.join('');
}

export function textTreatmentCss(treatment: TextTreatmentEntry | undefined): string {
  if (!treatment) return '';
  const parts: string[] = [];
  const family = treatment.font_family?.trim().replace(/["';{}<>]/g, '');
  if (family && family !== 'Système') parts.push(`font-family:'${family}',${STAGE_FONT};`);
  if (treatment.font_weight != null) parts.push(`font-weight:${treatment.font_weight};`);
  if (treatment.letter_spacing_px != null) parts.push(`letter-spacing:${treatment.letter_spacing_px}px;`);
  if (treatment.line_height != null) parts.push(`line-height:${treatment.line_height};`);
  if (treatment.max_width_percent != null) parts.push(`max-width:${treatment.max_width_percent}%;`);
  if (treatment.wrap === false) parts.push('white-space:pre;');
  const { outline, shadow, background, frame } = treatment;
  if (outline && outline.width_px > 0) {
    parts.push(`-webkit-text-stroke:${outline.width_px}px ${outline.color_hex};paint-order:stroke fill;`);
  }
  if (shadow) parts.push(`text-shadow:${shadow.offset_x_px}px ${shadow.offset_y_px}px ${shadow.blur_px}px ${shadow.color_hex};`);
  if (background) {
    parts.push(`background:${background.color_hex};padding:${background.padding_y_px}px ${background.padding_x_px}px;border-radius:${background.radius_px}px;`);
  }
  if (frame && frame.width_px > 0) {
    parts.push(`outline:${frame.width_px}px solid ${frame.color_hex};outline-offset:${frame.padding_px * 0.25}px;border-radius:${frame.radius_px}px;`);
  }
  return parts.join('');
}

const FILL = 'position:absolute;inset:0;width:100%;height:100%;pointer-events:none;';

function progressOf(clip: { start_us: number; duration_us: number }, timeUs: number) {
  const localUs = Math.max(0, timeUs - clip.start_us);
  return {
    localUs,
    progress: clip.duration_us > 0 ? Math.min(1, localUs / clip.duration_us) : 0,
    rigIntro: Math.min(1, localUs / Math.min(500_000, Math.max(1, clip.duration_us * 0.35))),
    patternIntro: Math.min(1, localUs / Math.max(clip.duration_us * 0.45, 400_000)),
  };
}

/** Motif ou rig vectoriel dessiné derrière le contenu d’un texte ou d’un graphisme. */
function vectorMarkup(clip: TextClip | GraphicClip, rig: VectorRigSpec | null | undefined, text: string, timeUs: number): string {
  const p = progressOf(clip, timeUs);
  if (rig) return `<div style="${FILL}">${renderVectorRigToSvgMarkup(rig, clip.color_hex, p.progress, p.rigIntro)}</div>`;
  const box = clip.box_style;
  if (!isMotionPattern(box?.procedural_pattern)) return '';
  const spec = {
    pattern: box.procedural_pattern,
    text,
    accent: clip.color_hex,
    surface: box.background_color_hex || '#0a0c10',
    border: box.border_color_hex || clip.color_hex,
    strokeWidth: (box.border_width_px ?? 0) > 0 ? Number(box.border_width_px) : 1.5,
  };
  return `<svg aria-hidden="true" viewBox="0 0 100 100" preserveAspectRatio="none" style="${FILL}overflow:visible">${motionPatternMarkup(spec, p.progress, p.patternIntro)}</svg>`;
}

function richContent(clip: TextClip | GraphicClip, timeUs: number): Pick<StageNode, 'widget' | 'codeMotion' | 'clock'> {
  const widget = clip.box_style?.html_widget;
  const spec = clip.box_style?.code_motion;
  const localUs = Math.max(0, Math.round(timeUs - clip.start_us));
  if (spec) {
    const params = { color: clip.color_hex, backgroundColor: clip.box_style?.background_color_hex ?? null, ...('text' in clip ? { text: clip.text } : { label: clip.label }) };
    return { codeMotion: { spec, params, timeUs: localUs, durationUs: clip.duration_us }, clock: String(localUs) };
  }
  if (!widget?.html_template) return {};
  const css = widget.css_template ?? '';
  const animated = /@keyframes|animation\s*:|<animate/i.test(css + widget.html_template);
  return { widget: { html: widget.html_template, css }, ...(animated ? { clock: String(localUs) } : {}) };
}

function anchorCss(clip: { clip_id: string; x_percent: number; y_percent: number }, options: DescribeOptions): string {
  const moved = options.anchorOverride?.(clip.clip_id);
  return `position:absolute;pointer-events:none;left:${moved?.xPercent ?? clip.x_percent}%;top:${moved?.yPercent ?? clip.y_percent}%;`;
}

const CENTER = 'display:flex;align-items:center;justify-content:center;box-sizing:border-box;';

function layerCss(comp: ExtendedComposition, clip: { clip_id: string; track_id: string; start_us: number }, timeUs: number, options: DescribeOptions, anchor?: string): string {
  return computeOverlayLayerStyle(
    { comp, clipId: clip.clip_id, trackId: clip.track_id, startUs: clip.start_us, timeUs, adjust: options.adjust, maskOverride: options.maskOverride },
    anchor,
  );
}

export function graphicNode(comp: ExtendedComposition, clip: GraphicClip, timeUs: number, options: DescribeOptions): StageNode {
  const box = clip.box_style;
  const rig = options.rigOverride?.clipId === clip.clip_id ? options.rigOverride.rig : box?.vector_rig;
  const pattern = isMotionPattern(box?.procedural_pattern);
  const drawn = Boolean(rig) || pattern;
  const size = drawn ? `width:${box?.width_percent ?? (rig ? 28 : 40)}%;height:${box?.height_percent ?? (rig ? 28 : 20)}%;background:transparent;border:none;` : '';
  return {
    key: `graphic:${clip.clip_id}`,
    clipId: clip.clip_id,
    kind: 'graphic',
    className: 'stage-graphic-overlay',
    style: `${anchorCss(clip, options)}${CENTER}font:600 28px/1.25 ${STAGE_FONT};text-align:center;color:${clip.color_hex};${layerCss(comp, clip, timeUs, options)}${boxStyleCss(box)}${size}`,
    html: `${vectorMarkup(clip, rig, '', timeUs)}${clip.placeholder_label ? `<span style="position:relative">${escapeXmlAttr(clip.placeholder_label)}</span>` : ''}`,
    ...richContent(clip, timeUs),
  };
}

export function textNode(comp: ExtendedComposition, clip: TextClip, timeUs: number, options: DescribeOptions): StageNode {
  const treatment = comp.text_audio?.treatments?.find((entry) => entry.clip_id === clip.clip_id);
  const box = clip.box_style;
  const pattern = box?.procedural_pattern;
  const plain = !box && !treatment?.background;
  const frame = (Math.max(0, timeUs - clip.start_us) / 1_000_000) * (comp.fps_num / Math.max(1, comp.fps_den));
  const block = textAnimationState(
    (comp.text_audio?.animations ?? []).filter((entry) => entry.clip_id === clip.clip_id && (entry.target ?? 'block') === 'block'),
    frame,
  );
  const wordReveal = (comp.text_audio?.animations ?? []).some((entry) => entry.clip_id === clip.clip_id && /word|group/.test(entry.recipe ?? ''));
  const opacity = block.opacity * (block.reveal !== null && !wordReveal ? block.reveal : 1);
  const moved = block.x || block.y || block.rot || block.sx !== 1 || block.sy !== 1 || opacity < 1;
  const inner = moved
    ? `opacity:${opacity.toFixed(4)};transform:translate(${block.x.toFixed(3)}px,${block.y.toFixed(3)}px) rotate(${block.rot.toFixed(3)}deg) scale(${block.sx.toFixed(4)},${block.sy.toFixed(4)});`
    : '';
  const flag = flagPattern(box?.procedural_flag_pattern);
  const star = flag?.star
    ? `<span style="position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);font-size:108px;line-height:1;color:${flag.star}">★</span>`
    : '';
  const marks = (comp.text_audio?.decorations ?? []).filter((entry) => entry.clip_id === clip.clip_id && !entry.token_ids?.length);
  const underline = marks.find((entry) => entry.kind === 'underline');
  const arrows = marks
    .filter((entry) => entry.kind === 'arrow')
    .map((entry) => `<span style="position:absolute;right:-.8em;top:-.5em;color:${entry.color_hex};font-size:${Math.max(4, Math.min(256, entry.thickness_px * 8))}px">↗</span>`)
    .join('');
  const patterned = isMotionPattern(pattern);
  const typed = patterned ? motionAnimatedText(pattern, clip.text, progressOf(clip, timeUs).patternIntro) : null;
  const words = typed === null ? animatedTextMarkup(comp, clip, timeUs) : escapeXmlAttr(typed);
  const tilt = pattern === 'angled_neon_badge' ? 'transform:rotate(-2.2deg);' : '';
  const shadow = (box?.background_color_hex || treatment?.background) && !treatment?.shadow ? 'none' : '0 2px 8px rgba(0,0,0,0.75)';
  const css = [
    anchorCss(clip, options),
    'display:inline-flex;align-items:center;justify-content:center;box-sizing:border-box;white-space:pre-wrap;',
    `font-family:${STAGE_FONT};font-size:${clip.font_size_px}px;font-weight:${clip.bold ? 800 : 500};line-height:1.2;`,
    `color:${clip.color_hex};text-align:${clip.alignment || 'center'};text-shadow:${shadow};`,
    plain ? 'max-width:90%;padding:4px 10px;border-radius:6px;' : '',
    options.hiddenClipId === clip.clip_id ? 'visibility:hidden;' : '',
    layerCss(comp, clip, timeUs, options),
    boxStyleCss(box),
    patterned || box?.vector_rig ? 'background:transparent;border:none;' : '',
    flag ? `background:${flag.background};overflow:hidden;` : '',
    textTreatmentCss(treatment),
    underline ? `text-decoration:underline ${underline.color_hex} ${underline.thickness_px}px;text-underline-offset:${underline.offset_px ?? 0}px;` : '',
  ];
  return {
    key: `text:${clip.clip_id}`,
    clipId: clip.clip_id,
    kind: 'text',
    className: 'stage-text-overlay',
    style: css.join(''),
    html: `${vectorMarkup(clip, box?.vector_rig, clip.text, timeUs)}<span style="position:relative;display:block;${inner}${tilt}">${words}</span>${star}${arrows}`,
    ...richContent(clip, timeUs),
  };
}

/** Tous les calques DOM visibles à `timeUs`, dans l’ordre des pistes (l’empilement vient de `z-index`). */
export function describeOverlays(comp: ExtendedComposition, timeUs: number, options: DescribeOptions): StageNode[] {
  const disabled = new Set(comp.disabled_clip_ids ?? []);
  const visible = new Set(comp.tracks.filter((track) => track.visible).map((track) => track.track_id));
  const solo = options.soloTrackIds;
  const on = (id: string, trackId: string, startUs: number, durationUs: number) =>
    !disabled.has(id) && visible.has(trackId) && (!solo?.size || solo.has(trackId)) && timeUs >= startUs && timeUs < startUs + durationUs;
  const drawn = <T extends { clip_id: string; track_id: string; start_us: number; duration_us: number }>(clips: T[]) =>
    clips
      .filter((c) => on(c.clip_id, c.track_id, c.start_us, c.duration_us) && evaluateAnimatedProperty(comp, c.clip_id, 'Opacity', timeUs - c.start_us) > 0.005)
      .sort((a, b) => trackZIndex(comp, a.track_id) - trackZIndex(comp, b.track_id));
  const nodes: StageNode[] = [];
  const decor = (key: string, part: { style: string; html: string } | null) => {
    if (part) nodes.push({ key, clipId: null, kind: 'decor', className: `stage-${key}`, ...part });
  };
  decor('world', stageBackdropMarkup(comp.stage_world));
  for (const instance of comp.image_sequencers ?? []) {
    const slot = sequencerSlotAt(instance, timeUs);
    if (slot === null || !on(instance.instance_id, instance.track_id, instance.start_us, instance.duration_us)) continue;
    nodes.push({
      key: `sequencer:${instance.instance_id}`,
      clipId: instance.instance_id,
      kind: 'sequencer',
      className: 'stage-sequencer',
      style: `${FILL}overflow:hidden;font-family:${STAGE_FONT};z-index:${trackZIndex(comp, instance.track_id)};`,
      html: imageSequencerMarkup(instance, slot, options.assetUrl),
    });
  }
  for (const clip of drawn(comp.graphic_clips)) nodes.push(graphicNode(comp, clip, timeUs, options));
  for (const clip of drawn(comp.text_clips)) nodes.push(textNode(comp, clip, timeUs, options));
  for (const clip of drawn(comp.quiz_clips)) {
    const quiz = quizClipMarkup(clip, timeUs - clip.start_us, comp.fps_num / Math.max(1, comp.fps_den), options.assetUrl);
    const fit = fitModeForClip(comp, clip.clip_id) === 'cover' ? Math.max : Math.min;
    const scale = fit(comp.width / 1080, comp.height / 1920);
    nodes.push({
      key: `quiz:${clip.clip_id}`,
      clipId: clip.clip_id,
      kind: 'quiz',
      className: 'stage-quiz-card qvh',
      style: `position:absolute;left:50%;top:50%;pointer-events:none;${quiz.style}${layerCss(comp, clip, timeUs, options, `translate(-50%, -50%) scale(${scale})`)}`,
      html: quiz.html,
    });
  }
  for (const element of comp.text_audio?.motion_elements ?? []) {
    const node = motionElementNode(comp, element, timeUs);
    if (node) nodes.push(node);
  }
  decor('lights', stageLightsMarkup(comp, timeUs));
  return nodes;
}

/** Effet « Vignette » des médias actifs : le plus fort l’emporte, posé juste au-dessus du média. */
export function mediaVignetteNode(comp: ExtendedComposition, clipIds: string[], zIndex: number): StageNode | null {
  const strength = clipIds.reduce((best, id) => Math.max(best, computeClipEffectsStyle(comp, id).vignetteIntensity), 0);
  if (strength <= 0) return null;
  return {
    key: 'vignette',
    clipId: null,
    kind: 'decor',
    className: 'stage-vignette',
    style: `${FILL}z-index:${zIndex};opacity:${strength};background:radial-gradient(circle, transparent 42%, ${VIGNETTE_EDGE} 100%);`,
    html: '',
  };
}
