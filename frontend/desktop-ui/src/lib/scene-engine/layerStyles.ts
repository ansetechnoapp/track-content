/**
 * Géométrie et style des calques visuels, en pixels natifs de la composition.
 * Seule source pour l’aperçu, l’export et la décision « GPU ou CSS ».
 */
import type { ExtendedComposition } from '../studio/studioTypes';
import type { ClipStageMeta, Composition, CompositionClipMask } from '../types';
import {
  evaluateEffectiveGradeAtTime,
  evaluateTransitionVisualAtTime,
  gradeSpecToCssFilter,
} from '../studio/visualFxWebgl2';
import {
  computeSlowZoomScale,
  evaluateAnimatedProperty,
  evaluateEffectiveClipTransform,
  evaluateStageCameraAt,
  evaluateStageClipDelta,
  evaluateStagePuppetDelta,
  type EffectiveClipTransform,
} from './stageEval';
import { finiteOr } from './vectorRig';

export function fitModeForClip(comp: ExtendedComposition | null, clipId: string): 'contain' | 'cover' {
  if (!comp || !clipId) return 'contain';
  const fit = String(
    comp.video_fit_modes?.[clipId] ?? comp.visual_fit_modes?.[clipId] ?? 'contain',
  ).toLowerCase();
  return fit === 'cover' ? 'cover' : 'contain';
}

const VALID_BLEND_MODES = new Set([
  'normal',
  'multiply',
  'screen',
  'overlay',
  'darken',
  'lighten',
  'color-dodge',
  'color-burn',
  'hard-light',
  'soft-light',
  'difference',
  'exclusion',
  'hue',
  'saturation',
  'color',
  'luminosity',
]);

export function computeClipEffectsStyle(
  comp: ExtendedComposition | null,
  clipId: string,
): { filter: string; mixBlendMode: string; vignetteIntensity: number } {
  const filters: string[] = [];
  let vignetteIntensity = 0;

  if (comp && clipId) {
    const effects = comp.clip_effects?.[clipId] ?? [];
    for (const effect of effects) {
      if (effect.enabled === false) continue;
      const kind = String(effect.kind ?? '').toLowerCase().replace(/[^a-z0-9]/g, '');
      const k = Math.max(0, Math.min(1, effect.intensity ?? 0.5));
      if (kind === 'blur' || kind === 'gaussianblur') {
        filters.push(`blur(${(k * 18).toFixed(1)}px)`);
      } else if (kind === 'brightness' || kind === 'exposure') {
        filters.push(`brightness(${(1 + (k - 0.5) * 1.2).toFixed(2)})`);
      } else if (kind === 'contrast') {
        filters.push(`contrast(${(1 + (k - 0.5) * 1.2).toFixed(2)})`);
      } else if (kind === 'saturation' || kind === 'saturate' || kind === 'colorboost') {
        filters.push(`saturate(${(k * 2).toFixed(2)})`);
      } else if (kind === 'coloradjust') {
        filters.push(`contrast(${(1 + k * 0.16).toFixed(2)}) saturate(${(1 + k * 0.18).toFixed(2)})`);
      } else if (kind === 'grayscale' || kind === 'monochrome' || kind === 'blackandwhite') {
        filters.push(`grayscale(${k.toFixed(2)})`);
      } else if (kind === 'sepia' || kind === 'warm' || kind === 'warmth' || kind === 'vintage') {
        filters.push(`sepia(${(k * 0.85).toFixed(2)})`);
      } else if (kind === 'huerotate' || kind === 'hue' || kind === 'tint') {
        filters.push(`hue-rotate(${Math.round((k - 0.5) * 360)}deg)`);
      } else if (kind === 'invert') {
        filters.push(`invert(${k.toFixed(2)})`);
      } else if (kind === 'shadow' || kind === 'dropshadow') {
        filters.push(
          `drop-shadow(0 ${Math.round(4 + k * 12)}px ${Math.round(8 + k * 20)}px rgba(0,0,0,${(0.35 + k * 0.5).toFixed(2)}))`,
        );
      } else if (kind === 'glow' || kind === 'bloom') {
        filters.push(
          `drop-shadow(0 0 ${Math.round(6 + k * 22)}px rgba(34,184,207,${(0.35 + k * 0.55).toFixed(2)}))`,
        );
      } else if (kind === 'vignette') {
        vignetteIntensity = Math.max(vignetteIntensity, k);
      }
    }

    if (comp.clip_visual_variations?.[clipId]?.subtle_look) {
      filters.push('contrast(1.06) saturate(1.08)');
    }
  }

  const rawBlend = String(comp?.clip_blend_modes?.[clipId] ?? 'normal')
    .toLowerCase()
    .replace(/_/g, '-');
  // « Addition » côté Rust : son équivalent CSS s’appelle `plus-lighter`.
  const mixBlendMode = rawBlend === 'add' ? 'plus-lighter' : VALID_BLEND_MODES.has(rawBlend) ? rawBlend : 'normal';

  return {
    filter: filters.length > 0 ? filters.join(' ') : 'none',
    mixBlendMode,
    vignetteIntensity,
  };
}

export function computeClipMaskCssParts(mask: CompositionClipMask | undefined): {
  css: string;
  extraFilter: string | null;
} {
  if (!mask) return { css: '', extraFilter: null };
  const cx = Math.max(0, Math.min(100, finiteOr(mask.x_percent, 50)));
  const cy = Math.max(0, Math.min(100, finiteOr(mask.y_percent, 50)));
  const w = Math.max(1, Math.min(100, finiteOr(mask.width_percent, 80)));
  const h = Math.max(1, Math.min(100, finiteOr(mask.height_percent, 80)));
  const left = Math.max(0, cx - w / 2);
  const right = Math.max(0, 100 - (cx + w / 2));
  const top = Math.max(0, cy - h / 2);
  const bottom = Math.max(0, 100 - (cy + h / 2));
  const feather = Math.max(0, finiteOr(mask.feather_px, 0));

  let css = '';
  if (mask.shape === 'ellipse') {
    if (mask.invert) {
      const rx = (w / 2).toFixed(2);
      const ry = (h / 2).toFixed(2);
      css = `-webkit-mask-image: radial-gradient(ellipse ${rx}% ${ry}% at ${cx.toFixed(2)}% ${cy.toFixed(2)}%, transparent 98%, #000 100%); mask-image: radial-gradient(ellipse ${rx}% ${ry}% at ${cx.toFixed(2)}% ${cy.toFixed(2)}%, transparent 98%, #000 100%);`;
    } else {
      css = `clip-path: ellipse(${(w / 2).toFixed(2)}% ${(h / 2).toFixed(2)}% at ${cx.toFixed(2)}% ${cy.toFixed(2)}%);`;
    }
  } else {
    const radius = mask.shape === 'rounded_rect' ? Math.max(0, finiteOr(mask.corner_radius_px, 12)) : 0;
    if (mask.invert) {
      const l = left.toFixed(2);
      const r = (100 - right).toFixed(2);
      const t = top.toFixed(2);
      const b = (100 - bottom).toFixed(2);
      css = `clip-path: polygon(evenodd, 0% 0%, 100% 0%, 100% 100%, 0% 100%, 0% 0%, ${l}% ${t}%, ${r}% ${t}%, ${r}% ${b}%, ${l}% ${b}%, ${l}% ${t}%);`;
    } else {
      css = `clip-path: inset(${top.toFixed(2)}% ${right.toFixed(2)}% ${bottom.toFixed(2)}% ${left.toFixed(2)}% round ${radius.toFixed(1)}px);`;
    }
  }

  return {
    css,
    extraFilter: feather > 0 ? `blur(${(feather * 0.25).toFixed(1)}px)` : null,
  };
}

export function resolveFocusZ(comp: Composition | null | undefined): number | null {
  const cam = comp?.stage_camera;
  if (!cam) return null;
  if (cam.focus_mode.mode === 'all_sharp') return null;
  if (cam.focus_mode.mode === 'manual_z') return cam.focus_mode.z;
  if (cam.focus_mode.mode === 'clip') {
    return comp?.clip_stage_meta?.[cam.focus_mode.clip_id]?.z_depth ?? 0;
  }
  return null;
}

export function computeStageDofBlurPx(clipZ: number, focusZ: number | null, aperture: number): number {
  if (focusZ === null || aperture <= 0.001) return 0;
  return Math.max(0, Math.min(18, Math.abs(clipZ - focusZ) * aperture * 14));
}

export function computeEffectiveStageZIndex(
  baseTrackZ: number,
  meta: ClipStageMeta | undefined,
  minCharacterZ: number | null,
): number {
  if (meta?.behind_characters && minCharacterZ !== null) {
    return minCharacterZ - 1;
  }
  return baseTrackZ;
}

export function getMinCharacterZ(
  comp: Composition | null | undefined,
  playheadUs = 0,
): number | null {
  if (!comp) return null;
  let minZ: number | null = null;
  const trackCount = comp.tracks.length;
  const trackOrder = new Map<string, number>();
  comp.tracks.forEach((t, idx) => {
    trackOrder.set(t.track_id, idx);
  });
  const check = (clipId: string, trackId: string, startUs: number, durationUs: number) => {
    if (comp.clip_stage_meta?.[clipId]?.role !== 'character') return;
    if (playheadUs < startUs || playheadUs > startUs + durationUs) return;
    const idx = trackOrder.get(trackId) ?? 0;
    const z = Math.max(1, trackCount - idx + 2);
    if (minZ === null || z < minZ) minZ = z;
  };
  comp.video_clips.forEach((c) => {
    check(c.clip_id, c.track_id, c.start_us, c.duration_us);
  });
  comp.image_clips.forEach((c) => {
    check(c.clip_id, c.track_id, c.start_us, c.duration_us);
  });
  comp.graphic_clips.forEach((c) => {
    check(c.clip_id, c.track_id, c.start_us, c.duration_us);
  });
  return minZ;
}

export interface StageLayerState {
  tx: number;
  ty: number;
  scaleX: number;
  scaleY: number;
  rotateDeg: number;
  opacityMul: number;
  blurPx: number;
  originXPct: number;
  originYPct: number;
  hasPuppet: boolean;
  zIndex: number;
}

/** Caméra 2,5D, actions de scène, marionnette et profondeur de champ d’un calque, en nombres. */
export function evaluateStageLayer(
  comp: Composition | null | undefined,
  clipId: string,
  baseTrackZ: number,
  timeUs: number,
): StageLayerState | null {
  if (!comp) return null;
  const hasCamera = (comp.stage_camera?.keyframes?.length ?? 0) > 0;
  const meta = comp.clip_stage_meta?.[clipId];
  const focusZ = resolveFocusZ(comp);
  if (!comp.stage_actions?.length && !hasCamera && !meta && focusZ === null) return null;
  const width = comp.width || 1920;
  const height = comp.height || 1080;
  const fps = (comp.fps_num || 30) / Math.max(1, comp.fps_den || 1);
  const frame = Math.max(0, Math.round((timeUs / 1_000_000) * fps));
  const zDepth = meta?.z_depth ?? 0;
  const cam = evaluateStageCameraAt(comp.stage_camera, frame);
  const parallax = 1 + zDepth * 0.45;
  const delta = evaluateStageClipDelta(comp.stage_actions, clipId, timeUs, width, height);
  const puppet = evaluateStagePuppetDelta(comp.stage_actions, clipId, meta?.body_rig, timeUs, width, height);
  const zoom = Math.max(0.1, cam.zoom * delta.scaleMul);
  return {
    tx: cam.panX * parallax + delta.dx + puppet.dx,
    ty: cam.panY * parallax + delta.dy + puppet.dy,
    scaleX: zoom * puppet.scaleX,
    scaleY: zoom * puppet.scaleY,
    rotateDeg: cam.tiltDeg + puppet.rotDeg,
    opacityMul: delta.opacityMul,
    blurPx: computeStageDofBlurPx(zDepth, focusZ, comp.stage_camera?.aperture ?? 0.45),
    originXPct: puppet.originXPct,
    originYPct: puppet.originYPct,
    hasPuppet: puppet.hasPuppet,
    zIndex: computeEffectiveStageZIndex(baseTrackZ, meta, getMinCharacterZ(comp, timeUs)),
  };
}

export type AdjustTransform = (
  transform: EffectiveClipTransform,
  clipId: string,
  trackId: string,
) => EffectiveClipTransform;

export interface LayerStyleParams {
  comp: ExtendedComposition;
  clipId: string;
  trackId: string;
  startUs: number;
  timeUs: number;
  /** Retouche en cours dans l’aperçu (glisser, caméra d’essai) ; absent à l’export. */
  adjust?: AdjustTransform;
  maskOverride?: { clipId: string; mask: CompositionClipMask } | null;
}

export interface LayerState {
  transform: EffectiveClipTransform;
  stage: StageLayerState | null;
  zIndex: number;
  opacity: number;
  filter: string;
  blendMode: string;
  mask: CompositionClipMask | undefined;
}

export function trackZIndex(comp: Pick<Composition, 'tracks'>, trackId: string): number {
  const index = Math.max(0, comp.tracks.findIndex((track) => track.track_id === trackId));
  return Math.max(1, comp.tracks.length - index + 2);
}

export function evaluateLayer(p: LayerStyleParams): LayerState {
  const localUs = Math.max(0, p.timeUs - p.startUs);
  const base = evaluateEffectiveClipTransform(p.comp, p.clipId, localUs, p.timeUs, (id, prop, t) =>
    evaluateAnimatedProperty(p.comp, id, prop, t),
  );
  const transform = p.adjust ? p.adjust(base, p.clipId, p.trackId) : base;
  const fx = computeClipEffectsStyle(p.comp, p.clipId);
  const baseZ = trackZIndex(p.comp, p.trackId);
  const stage = evaluateStageLayer(p.comp, p.clipId, baseZ, p.timeUs);
  return {
    transform,
    stage,
    zIndex: stage?.zIndex ?? baseZ,
    opacity: Math.max(0, Math.min(1, transform.opacity * (stage?.opacityMul ?? 1))),
    filter: fx.filter === 'none' ? '' : fx.filter,
    blendMode: fx.mixBlendMode,
    mask: p.maskOverride?.clipId === p.clipId ? p.maskOverride.mask : p.comp.clip_masks?.[p.clipId],
  };
}

const px = (value: number) => `${Number(value.toFixed(3))}px`;
const num = (value: number) => String(Number(value.toFixed(5)));

function stageCss(stage: StageLayerState | null): string {
  if (!stage) return '';
  const parts: string[] = [];
  const moves =
    Math.abs(stage.tx) > 0.01 ||
    Math.abs(stage.ty) > 0.01 ||
    Math.abs(stage.scaleX - 1) > 0.0001 ||
    Math.abs(stage.scaleY - 1) > 0.0001 ||
    Math.abs(stage.rotateDeg) > 0.001;
  if (moves) {
    parts.push(`translate:${px(stage.tx)} ${px(stage.ty)};scale:${num(stage.scaleX)} ${num(stage.scaleY)};rotate:${num(stage.rotateDeg)}deg;`);
  }
  if (stage.hasPuppet) parts.push(`transform-origin:${num(stage.originXPct)}% ${num(stage.originYPct)}%;`);
  return parts.join('');
}

function finishCss(state: LayerState, transform: string, extraFilter: string): string {
  const mask = computeClipMaskCssParts(state.mask);
  const blur = (state.stage?.blurPx ?? 0) > 0.1 ? `blur(${(state.stage?.blurPx ?? 0).toFixed(1)}px)` : '';
  const filter = [state.filter, mask.extraFilter ?? '', extraFilter, blur].filter(Boolean).join(' ');
  return [
    `z-index:${state.zIndex};`,
    transform ? `transform:${transform};` : '',
    state.opacity < 0.9995 ? `opacity:${num(state.opacity)};` : '',
    filter ? `filter:${filter};` : '',
    state.blendMode !== 'normal' ? `mix-blend-mode:${state.blendMode};` : '',
    mask.css,
    stageCss(state.stage),
  ].join('');
}

/** Échelles d’un média : variations comprises (miroir, recadrage 4 %, zoom lent 8 %). */
export function mediaScale(
  comp: ExtendedComposition,
  clipId: string,
  localUs: number,
  durationUs: number,
  transform: EffectiveClipTransform,
): { x: number; y: number } {
  const variations = comp.clip_visual_variations?.[clipId];
  const zoom = (variations?.reframe_crop ? 1.04 : 1) * computeSlowZoomScale(comp, clipId, localUs, durationUs);
  return { x: transform.scaleX * zoom * (variations?.flip_horizontal ? -1 : 1), y: transform.scaleY * zoom };
}

export interface MediaLayerRef {
  clipId: string;
  trackId: string;
  startUs: number;
  durationUs: number;
}

/** Style d’un média posé en CSS (aucun effet GPU, ou WebGL 2 indisponible). */
export function computeVisualLayerStyle(
  p: Omit<LayerStyleParams, 'clipId' | 'trackId' | 'startUs'> & { layer: MediaLayerRef },
): string {
  const { layer, comp, timeUs } = p;
  const state = evaluateLayer({ ...p, clipId: layer.clipId, trackId: layer.trackId, startUs: layer.startUs });
  const t = state.transform;
  const scale = mediaScale(comp, layer.clipId, Math.max(0, timeUs - layer.startUs), layer.durationUs, t);
  const transition = evaluateTransitionVisualAtTime(comp, layer.clipId, timeUs);
  const grade = gradeSpecToCssFilter(evaluateEffectiveGradeAtTime(comp, layer.clipId, timeUs)).filter;
  const extra = [grade];
  let shift = px(t.posX);
  if (transition) {
    state.opacity *= transition.opacityMul;
    scale.x *= transition.scaleMul;
    scale.y *= transition.scaleMul;
    if (Math.abs(transition.translateXPct) > 0.01) shift = `calc(${px(t.posX)} + ${num(transition.translateXPct)}%)`;
    if (transition.blurPx > 0.1) extra.push(`blur(${transition.blurPx.toFixed(1)}px)`);
    if (transition.dipOpacity > 0.01) {
      extra.push(`brightness(${transition.dipColor === '#ffffff' ? (1 + transition.dipOpacity * 3).toFixed(3) : (1 - transition.dipOpacity).toFixed(3)})`);
    }
  }
  const css = finishCss(
    state,
    `translate(${shift}, ${px(t.posY)}) rotate(${num(t.rotationDeg)}deg) scale(${num(scale.x)}, ${num(scale.y)})`,
    extra.filter(Boolean).join(' '),
  );
  return transition && transition.clipPath !== 'none' ? `${css}clip-path:${transition.clipPath};` : css;
}

/** Style d’un calque ancré en pourcentage (texte, graphisme, quiz), centré sur son ancre. */
export function computeOverlayLayerStyle(p: LayerStyleParams, anchor = 'translate(-50%, -50%)'): string {
  const state = evaluateLayer(p);
  const t = state.transform;
  return finishCss(
    state,
    `${anchor} translate(${px(t.posX)}, ${px(t.posY)}) rotate(${num(t.rotationDeg)}deg) scale(${num(t.scaleX)}, ${num(t.scaleY)})`,
    '',
  );
}
