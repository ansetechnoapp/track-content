import type {
  CharacterBodyRig,
  ClipStageMeta,
  Composition,
  StageActionClip,
  StageActionKind,
  StageCameraTrack,
  StageSemanticRole,
  StageUnifiedEasing,
} from '../../../lib/types';

export interface StageActionCatalogItem {
  kind: StageActionKind;
  label: string;
  shortLabel: string;
  color: string;
  defaultDurationUs: number;
}

export const STAGE_ACTION_CATALOG: StageActionCatalogItem[] = [
  { kind: 'rise_in', label: 'Montée douce', shortLabel: 'Montée', color: '#22b8cf', defaultDurationUs: 800_000 },
  { kind: 'slide_left', label: 'Glisser depuis gauche', shortLabel: 'Glisser ←', color: '#5c7cfa', defaultDurationUs: 750_000 },
  { kind: 'slide_right', label: 'Glisser depuis droite', shortLabel: 'Glisser →', color: '#7950f2', defaultDurationUs: 750_000 },
  { kind: 'drop_in', label: 'Descente souple', shortLabel: 'Descente', color: '#20c997', defaultDurationUs: 750_000 },
  { kind: 'scale_pop', label: 'Apparition échelle', shortLabel: 'Apparition', color: '#fcc419', defaultDurationUs: 650_000 },
  { kind: 'zoom_push', label: 'Zoom subtil', shortLabel: 'Zoom', color: '#ff922b', defaultDurationUs: 2_000_000 },
  { kind: 'float_idle', label: 'Flottement organique', shortLabel: 'Flottement', color: '#e64980', defaultDurationUs: 2_500_000 },
  { kind: 'head_tilt', label: 'Inclinaison tête', shortLabel: 'Tête', color: '#12b886', defaultDurationUs: 1_800_000 },
  { kind: 'breathing', label: 'Respiration', shortLabel: 'Respiration', color: '#4dabf7', defaultDurationUs: 2_600_000 },
  { kind: 'subtle_nod', label: 'Hochement subtil', shortLabel: 'Hochement', color: '#9775fa', defaultDurationUs: 1_400_000 },
  { kind: 'lean_in', label: 'Avancée', shortLabel: 'Avancée', color: '#ffa94d', defaultDurationUs: 1_200_000 },
];

export const STAGE_PUPPET_ACTION_KINDS: StageActionKind[] = ['head_tilt', 'breathing', 'subtle_nod', 'lean_in'];

export const DEFAULT_CHARACTER_RIG: CharacterBodyRig = {
  head: [50, 18],
  shoulders: [50, 34],
  pelvis: [50, 62],
  auto_fitted: false,
  enabled: true,
};

export const STAGE_EASING_OPTIONS: Array<{ id: StageUnifiedEasing; label: string }> = [
  { id: 'smooth', label: 'Smooth' },
  { id: 'snappy', label: 'Snappy' },
  { id: 'expo_out', label: 'Expo Out' },
  { id: 'linear', label: 'Linear' },
  { id: 'overshoot', label: 'Overshoot' },
];

export const STAGE_ROLE_LABELS: Record<StageSemanticRole, string> = {
  character: 'Personnage',
  prop: 'Objet',
  background: 'Décor',
  title: 'Titre',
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
  comp.tracks.forEach((t, idx) => trackOrder.set(t.track_id, idx));
  const check = (clipId: string, trackId: string, startUs: number, durationUs: number) => {
    if (comp.clip_stage_meta?.[clipId]?.role !== 'character') return;
    if (playheadUs < startUs || playheadUs > startUs + durationUs) return;
    const idx = trackOrder.get(trackId) ?? 0;
    const z = Math.max(1, trackCount - idx + 2);
    if (minZ === null || z < minZ) minZ = z;
  };
  comp.video_clips.forEach((c) => check(c.clip_id, c.track_id, c.start_us, c.duration_us));
  comp.image_clips.forEach((c) => check(c.clip_id, c.track_id, c.start_us, c.duration_us));
  comp.graphic_clips.forEach((c) => check(c.clip_id, c.track_id, c.start_us, c.duration_us));
  return minZ;
}

export function detectFloatingGroundWarning(
  meta: ClipStageMeta | undefined,
  positionY: number,
): boolean {
  if (!meta) return false;
  if (meta.role !== 'character' && meta.role !== 'prop') return false;
  return positionY < -12 || meta.ground_offset_y < -5;
}

export function applyStageVisualEvaluation(
  comp: Composition | null | undefined,
  clipId: string,
  baseTrackZ: number,
  playheadUs: number,
  stageScale: number,
  baseStyle: string,
): string {
  if (!comp || (!comp.stage_actions?.length && !comp.stage_camera && !comp.clip_stage_meta?.[clipId])) {
    return baseStyle;
  }
  const meta = comp.clip_stage_meta?.[clipId];
  const zDepth = meta?.z_depth ?? 0;
  const fps = (comp.fps_num || 30) / Math.max(1, comp.fps_den || 1);
  const frame = Math.max(0, Math.round((playheadUs / 1_000_000) * fps));
  const cam = evaluateStageCameraAt(comp.stage_camera, frame);
  const parallax = 1 + zDepth * 0.45;
  const delta = evaluateStageClipDelta(
    comp.stage_actions,
    clipId,
    playheadUs,
    comp.width || 1920,
    comp.height || 1080,
  );
  const focusZ = resolveFocusZ(comp);
  const blurPx = computeStageDofBlurPx(zDepth, focusZ, comp.stage_camera?.aperture ?? 0.45);
  const zIdx = computeEffectiveStageZIndex(baseTrackZ, meta, getMinCharacterZ(comp, playheadUs));
  const puppet = evaluateStagePuppetDelta(
    comp.stage_actions,
    clipId,
    meta?.body_rig,
    playheadUs,
    comp.width || 1920,
    comp.height || 1080,
  );
  const camTx = (cam.panX * parallax + delta.dx + puppet.dx) * stageScale;
  const camTy = (cam.panY * parallax + delta.dy + puppet.dy) * stageScale;
  const camScale = Math.max(0.1, cam.zoom * delta.scaleMul);
  let styled = baseStyle;
  if (delta.opacityMul < 0.999) {
    if (/opacity\s*:\s*([0-9.]+)/i.test(styled)) {
      styled = styled.replace(/opacity\s*:\s*([0-9.]+)/i, (_m, v) =>
        `opacity: ${(Math.max(0, Number(v)) * delta.opacityMul).toFixed(3)}`,
      );
    } else {
      styled = `${styled}; opacity: ${delta.opacityMul.toFixed(3)}`;
    }
  }
  if (blurPx > 0.1) {
    if (/filter\s*:\s*([^;]+)/i.test(styled)) {
      styled = styled.replace(/filter\s*:\s*([^;]+)/i, (_m, v) => `filter: ${v.trim()} blur(${blurPx.toFixed(1)}px)`);
    } else {
      styled = `${styled}; filter: blur(${blurPx.toFixed(1)}px)`;
    }
  }
  const rotateDeg = cam.tiltDeg + puppet.rotDeg;
  const scaleX = camScale * puppet.scaleX;
  const scaleY = camScale * puppet.scaleY;
  const parts = [styled];
  if (
    Math.abs(camTx) > 0.01 ||
    Math.abs(camTy) > 0.01 ||
    Math.abs(scaleX - 1) > 0.001 ||
    Math.abs(scaleY - 1) > 0.001 ||
    Math.abs(rotateDeg) > 0.01
  ) {
    parts.push(`translate: ${camTx.toFixed(1)}px ${camTy.toFixed(1)}px`);
    parts.push(`scale: ${scaleX.toFixed(4)} ${scaleY.toFixed(4)}`);
    if (Math.abs(rotateDeg) > 0.01) parts.push(`rotate: ${rotateDeg.toFixed(2)}deg`);
  }
  if (puppet.hasPuppet) {
    parts.push(`transform-origin: ${puppet.originXPct.toFixed(1)}% ${puppet.originYPct.toFixed(1)}%`);
  }
  if (zIdx !== baseTrackZ) parts.push(`z-index: ${zIdx}`);
  return parts.join('; ');
}

export function applyStageOverlayEvaluation(
  comp: Composition | null | undefined,
  clipId: string,
  baseTrackZ: number,
  playheadUs: number,
  stageScale: number,
  baseStyle: string,
): string {
  return applyStageVisualEvaluation(comp, clipId, baseTrackZ, playheadUs, stageScale, baseStyle);
}

export function resolveStageClipLabel(comp: Composition | null | undefined, clipId: string): string {
  if (!comp) return `Calque ${clipId.slice(-5)}`;
  const assetName = (assetId: string) => comp.assets?.find((a) => a.asset_id === assetId)?.name;
  const v = comp.video_clips.find((c) => c.clip_id === clipId);
  if (v) return assetName(v.asset_id) || `Vidéo ${clipId.slice(-5)}`;
  const img = comp.image_clips.find((c) => c.clip_id === clipId);
  if (img) return assetName(img.asset_id) || `Image ${clipId.slice(-5)}`;
  const g = comp.graphic_clips.find((c) => c.clip_id === clipId);
  if (g) return g.label || `Graphique ${clipId.slice(-5)}`;
  const t = comp.text_clips.find((c) => c.clip_id === clipId);
  if (t) return t.text?.trim().slice(0, 28) || `Texte ${clipId.slice(-5)}`;
  const q = comp.quiz_clips.find((c) => c.clip_id === clipId);
  if (q) return q.draft?.question?.trim().slice(0, 28) || `Quiz ${clipId.slice(-5)}`;
  return `Calque ${clipId.slice(-5)}`;
}
