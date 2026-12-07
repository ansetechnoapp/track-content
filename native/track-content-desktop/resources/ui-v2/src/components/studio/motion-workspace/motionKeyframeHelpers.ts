import { normalizeAnimationProperty } from '../../../lib/studio/studioHelpers';

export const MOTION_ANIM_PROPERTIES = [
  { id: 'PositionX', label: 'Position X', unit: 'px' },
  { id: 'PositionY', label: 'Position Y', unit: 'px' },
  { id: 'ScaleX', label: 'Échelle X', unit: '×' },
  { id: 'ScaleY', label: 'Échelle Y', unit: '×' },
  { id: 'RotationDegrees', label: 'Rotation', unit: '°' },
  { id: 'Opacity', label: 'Opacité', unit: '%' },
] as const;

export function keyframeSelectionKey(clipId: string, property: string, frame: number): string {
  return `${clipId}::${normalizeAnimationProperty(property)}::${frame}`;
}

export function parseKeyframeSelectionKey(
  key: string,
): { clipId: string; property: string; frame: number } | null {
  const parts = key.split('::');
  if (parts.length !== 3) return null;
  const frame = Number(parts[2]);
  if (!Number.isFinite(frame)) return null;
  return { clipId: parts[0], property: parts[1], frame };
}

export function computeShiftedFrames(
  entries: Array<{ key: string; frame: number }>,
  deltaFrames: number,
  maxFrame: number,
): Map<string, number> {
  const result = new Map<string, number>();
  const bound = Math.max(0, Math.round(maxFrame));
  for (const entry of entries) {
    const next = Math.max(0, Math.min(bound, Math.round(entry.frame + deltaFrames)));
    result.set(entry.key, next);
  }
  return result;
}

export function computeStretchedFrames(
  entries: Array<{ key: string; frame: number }>,
  draggedKey: string,
  nextDraggedFrame: number,
  maxFrame: number,
): Map<string, number> {
  const result = new Map<string, number>();
  if (entries.length === 0) return result;
  const bound = Math.max(0, Math.round(maxFrame));
  const clampedTarget = Math.max(0, Math.min(bound, Math.round(nextDraggedFrame)));

  const dragged = entries.find((e) => e.key === draggedKey);
  if (!dragged || entries.length === 1) {
    for (const e of entries) result.set(e.key, clampedTarget);
    return result;
  }

  let minFrame = Infinity;
  let maxOrigFrame = -Infinity;
  for (const e of entries) {
    if (e.frame < minFrame) minFrame = e.frame;
    if (e.frame > maxOrigFrame) maxOrigFrame = e.frame;
  }

  const anchor = dragged.frame >= (minFrame + maxOrigFrame) / 2 ? minFrame : maxOrigFrame;
  const origSpan = dragged.frame - anchor;
  if (Math.abs(origSpan) < 0.001) {
    for (const e of entries) result.set(e.key, e.frame);
    return result;
  }

  const nextSpan = clampedTarget - anchor;
  const scale = nextSpan / origSpan;
  for (const e of entries) {
    const stretched = anchor + (e.frame - anchor) * scale;
    result.set(e.key, Math.max(0, Math.min(bound, Math.round(stretched))));
  }
  return result;
}

export function sampleCubicBezierSpeedProfile(
  x1: number,
  y1: number,
  x2: number,
  y2: number,
  samples = 48,
): { points: Array<{ x: number; speed: number }>; peakMultiplier: number } {
  const pts: Array<{ x: number; speed: number }> = [];
  const count = Math.max(8, samples);
  let maxSpeed = 0.001;

  const raw: Array<{ x: number; speed: number }> = [];
  for (let i = 0; i <= count; i += 1) {
    const t = i / count;
    const mt = 1 - t;
    const x = 3 * mt * mt * t * x1 + 3 * mt * t * t * x2 + t * t * t;
    const dx = 3 * mt * mt * x1 + 6 * mt * t * (x2 - x1) + 3 * t * t * (1 - x2);
    const dy = 3 * mt * mt * y1 + 6 * mt * t * (y2 - y1) + 3 * t * t * (1 - y2);
    const speed = Math.abs(dx) > 0.0005 ? Math.abs(dy / dx) : Math.abs(dy) * 20;
    if (speed > maxSpeed) maxSpeed = speed;
    raw.push({ x, speed });
  }

  for (const p of raw) {
    pts.push({
      x: Math.max(0, Math.min(1, p.x)),
      speed: Math.max(0, Math.min(1, p.speed / maxSpeed)),
    });
  }
  return { points: pts, peakMultiplier: maxSpeed };
}

export function sampleCubicBezierSpeed(
  x1: number,
  y1: number,
  x2: number,
  y2: number,
  samples = 48,
): Array<{ x: number; speed: number }> {
  return sampleCubicBezierSpeedProfile(x1, y1, x2, y2, samples).points;
}

export function clampBezierHandle(
  x: number,
  y: number,
  snapGrid: boolean,
): { x: number; y: number } {
  let cx = Math.max(0, Math.min(1, x));
  let cy = Math.max(-0.5, Math.min(1.5, y));
  if (snapGrid) {
    cx = Math.round(cx * 20) / 20;
    cy = Math.round(cy * 20) / 20;
  }
  return { x: cx, y: cy };
}
