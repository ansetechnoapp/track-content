/**
 * Évaluateur unique de la scène, partagé par l’aperçu WebView2 et l’export MP4.
 * TypeScript pur : aucune rune Svelte, aucun accès au DOM.
 */
import type { ExtendedComposition, KeyframeInterpolationValue } from '../studio/studioTypes';
import type {
  CharacterBodyRig,
  Composition,
  StageActionClip,
  StageCameraTrack,
  StageUnifiedEasing,
} from '../types';

const ANIM_PROP_CANONICAL: Record<string, string> = {
  positionx: 'position_x',
  positiony: 'position_y',
  scalex: 'scale_x',
  scaley: 'scale_y',
  rotation: 'rotation_degrees',
  rotationdegrees: 'rotation_degrees',
};

export function normalizeAnimationProperty(property: string): string {
  const key = property.trim().toLowerCase().replace(/[\s-]+/g, '_');
  return ANIM_PROP_CANONICAL[key.replace(/_/g, '')] ?? key;
}

export interface NormalizedKeyframeInterpolation {
  kind: 'Hold' | 'Linear' | 'CubicBezier';
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

export function normalizeKeyframeInterpolation(
  interp: KeyframeInterpolationValue | null | undefined,
): NormalizedKeyframeInterpolation {
  const defaults = { x1: 0.25, y1: 0.1, x2: 0.25, y2: 1.0 };
  if (!interp) return { kind: 'Linear', ...defaults };
  if (typeof interp === 'string') {
    return interp.trim().toLowerCase() === 'hold'
      ? { kind: 'Hold', ...defaults }
      : { kind: 'Linear', ...defaults };
  }
  if ('kind' in interp) {
    if (interp.kind === 'hold') return { kind: 'Hold', ...defaults };
    if (interp.kind === 'cubic_bezier') {
      return {
        kind: 'CubicBezier',
        x1: Number.isFinite(interp.x1) ? interp.x1 : defaults.x1,
        y1: Number.isFinite(interp.y1) ? interp.y1 : defaults.y1,
        x2: Number.isFinite(interp.x2) ? interp.x2 : defaults.x2,
        y2: Number.isFinite(interp.y2) ? interp.y2 : defaults.y2,
      };
    }
    return { kind: 'Linear', ...defaults };
  }
  if ('CubicBezier' in interp && interp.CubicBezier) {
    const c = interp.CubicBezier;
    return {
      kind: 'CubicBezier',
      x1: Number.isFinite(c.x1) ? c.x1 : defaults.x1,
      y1: Number.isFinite(c.y1) ? c.y1 : defaults.y1,
      x2: Number.isFinite(c.x2) ? c.x2 : defaults.x2,
      y2: Number.isFinite(c.y2) ? c.y2 : defaults.y2,
    };
  }
  return { kind: 'Linear', ...defaults };
}

function cubicBezierSample(t: number, p1: number, p2: number): number {
  const inv = 1 - t;
  return 3 * inv * inv * t * p1 + 3 * inv * t * t * p2 + t * t * t;
}

function bezierParameterForX(targetX: number, x1: number, x2: number): number {
  let lo = 0;
  let hi = 1;
  for (let i = 0; i < 24; i++) {
    const mid = 0.5 * (lo + hi);
    const x = cubicBezierSample(mid, x1, x2);
    if (x < targetX) lo = mid;
    else hi = mid;
  }
  return 0.5 * (lo + hi);
}

export function evaluateCubicBezierProgress(
  progress: number,
  x1: number,
  y1: number,
  x2: number,
  y2: number,
): number {
  const clamped = Math.max(0, Math.min(1, progress));
  const param = bezierParameterForX(clamped, Math.max(0, Math.min(1, x1)), Math.max(0, Math.min(1, x2)));
  return cubicBezierSample(param, y1, y2);
}

/** Évalue une propriété animée à `localTimeUs` (parité `evaluate_property` dans `animation.rs`). */
export function evaluateAnimatedProperty(
  comp: ExtendedComposition | null,
  clipId: string,
  property: string,
  localTimeUs: number,
): number {
  const targetProp = normalizeAnimationProperty(property);
  const defaultVal =
    targetProp === 'scale_x' || targetProp === 'scale_y' || targetProp === 'opacity' ? 1.0 : 0.0;
  if (!comp?.keyframes) return defaultVal;
  const keys = comp.keyframes
    .filter((k) => k.clip_id === clipId && normalizeAnimationProperty(k.property) === targetProp)
    .sort((a, b) => a.frame - b.frame);
  if (keys.length === 0) return defaultVal;
  const fps = comp.fps_den > 0 ? comp.fps_num / comp.fps_den : 30;
  const currentFrame = Math.max(0, (localTimeUs / 1_000_000) * fps);
  if (currentFrame <= keys[0].frame) return keys[0].value;
  if (currentFrame >= keys[keys.length - 1].frame) return keys[keys.length - 1].value;
  for (let i = 0; i < keys.length - 1; i++) {
    const a = keys[i];
    const b = keys[i + 1];
    if (currentFrame >= a.frame && currentFrame <= b.frame) {
      const interp = normalizeKeyframeInterpolation(a.interpolation);
      if (interp.kind === 'Hold') return a.value;
      const span = Math.max(1, b.frame - a.frame);
      const t = (currentFrame - a.frame) / span;
      const eased =
        interp.kind === 'CubicBezier'
          ? evaluateCubicBezierProgress(t, interp.x1, interp.y1, interp.x2, interp.y2)
          : t;
      return a.value + (b.value - a.value) * eased;
    }
  }
  return keys[keys.length - 1].value;
}

export interface EffectiveClipTransform {
  posX: number;
  posY: number;
  scaleX: number;
  scaleY: number;
  rotationDeg: number;
  opacity: number;
}

export function evaluateEffectiveClipTransform(
  comp: Composition | null,
  clipId: string,
  localUs: number,
  playheadUs: number,
  evaluateProp: (id: string, prop: string, t: number) => number
): EffectiveClipTransform {
  let posX = evaluateProp(clipId, 'PositionX', localUs);
  let posY = evaluateProp(clipId, 'PositionY', localUs);
  let scaleX = evaluateProp(clipId, 'ScaleX', localUs);
  let scaleY = evaluateProp(clipId, 'ScaleY', localUs);
  let rotationDeg = evaluateProp(clipId, 'RotationDegrees', localUs);
  let opacity = evaluateProp(clipId, 'Opacity', localUs);

  const groups = comp?.transform_groups ?? [];
  const group = groups.find((g) => Array.isArray(g.member_clip_ids) && g.member_clip_ids.includes(clipId));
  if (group && comp) {
    const allStarts: number[] = [];
    for (const mid of group.member_clip_ids) {
      const found =
        comp.video_clips.find((c) => c.clip_id === mid) ??
        comp.image_clips.find((c) => c.clip_id === mid) ??
        comp.text_clips.find((c) => c.clip_id === mid) ??
        comp.graphic_clips.find((c) => c.clip_id === mid) ??
        comp.quiz_clips.find((c) => c.clip_id === mid);
      if (found) allStarts.push(found.start_us);
    }
    const groupStartUs = allStarts.length > 0 ? Math.min(...allStarts) : 0;
    const groupLocalUs = Math.max(0, playheadUs - groupStartUs);
    posX += evaluateProp(group.group_id, 'PositionX', groupLocalUs);
    posY += evaluateProp(group.group_id, 'PositionY', groupLocalUs);
    scaleX *= evaluateProp(group.group_id, 'ScaleX', groupLocalUs);
    scaleY *= evaluateProp(group.group_id, 'ScaleY', groupLocalUs);
    rotationDeg += evaluateProp(group.group_id, 'RotationDegrees', groupLocalUs);
    opacity *= evaluateProp(group.group_id, 'Opacity', groupLocalUs);
  }

  return { posX, posY, scaleX, scaleY, rotationDeg, opacity };
}

export function computeSlowZoomScale(
  comp: ExtendedComposition | null,
  clipId: string,
  localUs: number,
  durationUs: number,
): number {
  if (comp?.clip_visual_variations?.[clipId]?.slow_zoom && durationUs > 0) {
    return 1 + 0.08 * Math.max(0, Math.min(1, localUs / durationUs));
  }
  return 1;
}

export const DEFAULT_CHARACTER_RIG: CharacterBodyRig = {
  head: [50, 18],
  shoulders: [50, 34],
  pelvis: [50, 62],
  auto_fitted: false,
  enabled: true,
};

function cubicSample(p1: number, p2: number, u: number): number {
  const inv = 1 - u;
  return 3 * inv * inv * u * p1 + 3 * inv * u * u * p2 + u * u * u;
}

function cubicDeriv(p1: number, p2: number, u: number): number {
  const inv = 1 - u;
  return 3 * inv * inv * p1 + 6 * inv * u * (p2 - p1) + 3 * u * u * (1 - p2);
}

function evalCubicBezier(x1: number, y1: number, x2: number, y2: number, x: number): number {
  if (x <= 0) return 0;
  if (x >= 1) return 1;
  let u = x;
  for (let i = 0; i < 8; i++) {
    const err = cubicSample(x1, x2, u) - x;
    if (Math.abs(err) < 1e-6) break;
    const d = cubicDeriv(x1, x2, u);
    if (Math.abs(d) < 1e-6) break;
    u = Math.max(0, Math.min(1, u - err / d));
  }
  return cubicSample(y1, y2, u);
}

export function evalUnifiedEasing(easing: StageUnifiedEasing | undefined, t: number): number {
  const clamped = Math.max(0, Math.min(1, t));
  switch (easing ?? 'smooth') {
    case 'linear':
      return clamped;
    case 'snappy':
      return evalCubicBezier(0.2, 0.9, 0.25, 1.0, clamped);
    case 'expo_out':
      return evalCubicBezier(0.16, 1.0, 0.3, 1.0, clamped);
    case 'overshoot':
      return evalCubicBezier(0.34, 1.56, 0.64, 1.0, clamped);
    case 'smooth':
    default:
      return evalCubicBezier(0.42, 0.0, 0.58, 1.0, clamped);
  }
}

export function evaluateStageCameraAt(
  track: StageCameraTrack | undefined,
  frame: number,
): { panX: number; panY: number; zoom: number; tiltDeg: number } {
  if (!track || !track.keyframes || track.keyframes.length === 0) {
    return { panX: 0, panY: 0, zoom: 1, tiltDeg: 0 };
  }
  const keys = [...track.keyframes].sort((a, b) => a.frame - b.frame);
  if (frame <= keys[0].frame) {
    return { panX: keys[0].pan_x, panY: keys[0].pan_y, zoom: keys[0].zoom, tiltDeg: keys[0].tilt_deg ?? 0 };
  }
  const last = keys[keys.length - 1];
  if (frame >= last.frame) {
    return { panX: last.pan_x, panY: last.pan_y, zoom: last.zoom, tiltDeg: last.tilt_deg ?? 0 };
  }
  for (let i = 0; i < keys.length - 1; i++) {
    const a = keys[i];
    const b = keys[i + 1];
    if (frame >= a.frame && frame <= b.frame) {
      if (a.frame === b.frame) {
        return { panX: b.pan_x, panY: b.pan_y, zoom: b.zoom, tiltDeg: b.tilt_deg ?? 0 };
      }
      const rawT = (frame - a.frame) / (b.frame - a.frame);
      const t = evalUnifiedEasing(track.unified_easing, rawT);
      return {
        panX: a.pan_x + (b.pan_x - a.pan_x) * t,
        panY: a.pan_y + (b.pan_y - a.pan_y) * t,
        zoom: a.zoom + (b.zoom - a.zoom) * t,
        tiltDeg: (a.tilt_deg ?? 0) + ((b.tilt_deg ?? 0) - (a.tilt_deg ?? 0)) * t,
      };
    }
  }
  return { panX: 0, panY: 0, zoom: 1, tiltDeg: 0 };
}

export function evaluateStageClipDelta(
  actions: StageActionClip[] | undefined,
  clipId: string,
  playheadUs: number,
  compWidth: number,
  compHeight: number,
): { dx: number; dy: number; scaleMul: number; opacityMul: number } {
  let dx = 0;
  let dy = 0;
  let scaleMul = 1;
  let opacityMul = 1;
  if (!actions || actions.length === 0) return { dx, dy, scaleMul, opacityMul };

  const w = Math.max(1, compWidth);
  const h = Math.max(1, compHeight);

  for (const action of actions) {
    if (action.target_clip_id !== clipId) continue;
    const endUs = action.start_us + action.duration_us;
    const dur = Math.max(1, action.duration_us);
    let rawT: number;
    if (
      action.kind === 'rise_in' ||
      action.kind === 'slide_left' ||
      action.kind === 'slide_right' ||
      action.kind === 'drop_in' ||
      action.kind === 'scale_pop'
    ) {
      if (playheadUs < action.start_us) rawT = 0;
      else if (playheadUs > endUs) continue;
      else rawT = Math.max(0, Math.min(1, (playheadUs - action.start_us) / dur));
    } else if (action.kind === 'zoom_push') {
      if (playheadUs < action.start_us) continue;
      else if (playheadUs > endUs) rawT = 1;
      else rawT = Math.max(0, Math.min(1, (playheadUs - action.start_us) / dur));
    } else {
      if (playheadUs < action.start_us || playheadUs > endUs) continue;
      rawT = Math.max(0, Math.min(1, (playheadUs - action.start_us) / dur));
    }
    const eased = evalUnifiedEasing(action.easing, rawT);
    const inv = 1 - eased;
    const intensity = action.intensity ?? 1;

    switch (action.kind) {
      case 'rise_in':
        dy += h * 0.14 * intensity * inv;
        opacityMul *= Math.max(0, Math.min(1, eased));
        break;
      case 'slide_left':
        dx -= w * 0.18 * intensity * inv;
        opacityMul *= Math.max(0, Math.min(1, rawT * 2.5));
        break;
      case 'slide_right':
        dx += w * 0.18 * intensity * inv;
        opacityMul *= Math.max(0, Math.min(1, rawT * 2.5));
        break;
      case 'drop_in':
        dy -= h * 0.14 * intensity * inv;
        opacityMul *= Math.max(0, Math.min(1, eased));
        break;
      case 'scale_pop':
        scaleMul *= Math.max(0.05, 0.72 + 0.28 * eased);
        opacityMul *= Math.max(0, Math.min(1, rawT * 3.0));
        break;
      case 'zoom_push':
        scaleMul *= 1 + 0.08 * intensity * eased;
        break;
      case 'float_idle':
        dy += h * 0.015 * intensity * Math.sin(rawT * Math.PI * 2);
        break;
    }
  }
  return { dx, dy, scaleMul, opacityMul };
}

/** Évaluation Puppet 2D, parité mathématique exacte avec `stage_puppet.rs`.
 *  `puppet.dx`/`dy` sont exprimés en pixels de la composition.
 */
export function evaluateStagePuppetDelta(
  actions: StageActionClip[] | undefined,
  clipId: string,
  bodyRig: CharacterBodyRig | null | undefined,
  playheadUs: number,
  compWidth: number,
  compHeight: number,
): {
  dx: number;
  dy: number;
  rotDeg: number;
  scaleX: number;
  scaleY: number;
  originXPct: number;
  originYPct: number;
  hasPuppet: boolean;
} {
  const rig = bodyRig && bodyRig.enabled !== false ? bodyRig : DEFAULT_CHARACTER_RIG;
  const pelvis = rig.pelvis ?? DEFAULT_CHARACTER_RIG.pelvis;
  const shoulders = rig.shoulders ?? DEFAULT_CHARACTER_RIG.shoulders;
  let dx = 0;
  let dy = 0;
  let rotDeg = 0;
  let scaleX = 1;
  let scaleY = 1;
  let originXPct = pelvis[0];
  let originYPct = pelvis[1];
  let hasPuppet = false;
  if (!actions || actions.length === 0) {
    return { dx, dy, rotDeg, scaleX, scaleY, originXPct, originYPct, hasPuppet };
  }
  const w = Math.max(1, compWidth);
  const h = Math.max(1, compHeight);
  for (const action of actions) {
    if (action.target_clip_id !== clipId) continue;
    const endUs = action.start_us + action.duration_us;
    const dur = Math.max(1, action.duration_us);
    const intensity = action.intensity ?? 1;
    const rawT = Math.max(0, Math.min(1, (playheadUs - action.start_us) / dur));
    switch (action.kind) {
      case 'head_tilt': {
        if (playheadUs < action.start_us || playheadUs > endUs) break;
        const phase = Math.sin(rawT * Math.PI * 2);
        rotDeg += 4.5 * intensity * phase;
        dx += w * 0.004 * intensity * phase;
        originXPct = shoulders[0];
        originYPct = shoulders[1];
        hasPuppet = true;
        break;
      }
      case 'breathing': {
        if (playheadUs < action.start_us || playheadUs > endUs) break;
        const cycle = 0.5 * (1 - Math.cos(rawT * Math.PI * 2));
        scaleY *= 1 + 0.018 * intensity * cycle;
        scaleX *= 1 - 0.006 * intensity * cycle;
        dy -= h * 0.004 * intensity * cycle;
        hasPuppet = true;
        break;
      }
      case 'subtle_nod': {
        if (playheadUs < action.start_us || playheadUs > endUs) break;
        const pulse = Math.max(0, Math.sin(rawT * Math.PI * 4));
        dy += h * 0.009 * intensity * pulse;
        rotDeg += 1.8 * intensity * pulse;
        originXPct = shoulders[0];
        originYPct = shoulders[1];
        hasPuppet = true;
        break;
      }
      case 'lean_in': {
        if (playheadUs < action.start_us) break;
        const eased = evalUnifiedEasing(action.easing, playheadUs > endUs ? 1 : rawT);
        scaleX *= 1 + 0.06 * intensity * eased;
        scaleY *= 1 + 0.06 * intensity * eased;
        rotDeg += 2 * intensity * eased;
        dy -= h * 0.012 * intensity * eased;
        hasPuppet = true;
        break;
      }
      default:
        break;
    }
  }
  return { dx, dy, rotDeg, scaleX, scaleY, originXPct, originYPct, hasPuppet };
}

/**
 * Signature d’état : deux images de même signature sont identiques au pixel près.
 * Elle porte sur le balisage final, donc aucune animation ne peut lui échapper.
 */
export function overlaySignatureAtFrame(
  frame: number,
  describe: (frame: number) => ReadonlyArray<{ key: string; style: string; html: string; clock?: string }>,
): string {
  return describe(frame)
    .map((node) => `${node.key}\u0001${node.style}\u0001${node.html}\u0001${node.clock ?? ''}`)
    .join('\u0002');
}
