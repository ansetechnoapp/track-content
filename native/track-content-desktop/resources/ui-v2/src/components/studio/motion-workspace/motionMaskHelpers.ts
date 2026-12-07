import type { ClipMaskShape, Composition, CompositionClipMask } from '../../../lib/types';

export interface ClipCanvasBox {
  width: number;
  height: number;
  centerX: number;
  centerY: number;
}

export interface ClipStageBoundsPct {
  left: number;
  top: number;
  width: number;
  height: number;
}

export type MaskResizeHandle = 'nw' | 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w';

function clamp(v: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, v));
}

function r2(v: number): number {
  return Math.round(v * 100) / 100;
}

export function computeClipStageBoundsPct(
  comp: Composition,
  box: ClipCanvasBox | null,
): ClipStageBoundsPct {
  if (!box) {
    return { left: 0, top: 0, width: 100, height: 100 };
  }
  const cw = Math.max(1, comp.width);
  const ch = Math.max(1, comp.height);
  const width = Math.max(2, (box.width / cw) * 100);
  const height = Math.max(2, (box.height / ch) * 100);
  const left = (box.centerX / cw) * 100 - width * 0.5;
  const top = (box.centerY / ch) * 100 - height * 0.5;
  return { left, top, width, height };
}

export function maskToCanvasRect(
  mask: CompositionClipMask,
  bounds: ClipStageBoundsPct,
): { left: number; top: number; width: number; height: number; cx: number; cy: number } {
  const width = (mask.width_percent / 100) * bounds.width;
  const height = (mask.height_percent / 100) * bounds.height;
  const cx = bounds.left + (mask.x_percent / 100) * bounds.width;
  const cy = bounds.top + (mask.y_percent / 100) * bounds.height;
  return {
    left: cx - width * 0.5,
    top: cy - height * 0.5,
    width,
    height,
    cx,
    cy,
  };
}

export function canvasPointToMaskPct(
  pt: { x: number; y: number },
  bounds: ClipStageBoundsPct,
): { x: number; y: number } {
  return {
    x: clamp(((pt.x - bounds.left) / Math.max(1, bounds.width)) * 100, 0, 100),
    y: clamp(((pt.y - bounds.top) / Math.max(1, bounds.height)) * 100, 0, 100),
  };
}

export function buildMaskFromCanvasDrag(
  start: { x: number; y: number },
  end: { x: number; y: number },
  bounds: ClipStageBoundsPct,
  shape: ClipMaskShape,
  shiftKey: boolean,
): CompositionClipMask {
  const s = canvasPointToMaskPct(start, bounds);
  const e = canvasPointToMaskPct(end, bounds);
  let dx = e.x - s.x;
  let dy = e.y - s.y;
  if (shiftKey) {
    const size = Math.max(Math.abs(dx), Math.abs(dy));
    dx = (dx >= 0 ? 1 : -1) * size;
    dy = (dy >= 0 ? 1 : -1) * size;
  }
  const left = clamp(Math.min(s.x, s.x + dx), 0, 95);
  const top = clamp(Math.min(s.y, s.y + dy), 0, 95);
  const right = clamp(Math.max(s.x, s.x + dx), left + 5, 100);
  const bottom = clamp(Math.max(s.y, s.y + dy), top + 5, 100);
  const w = clamp(right - left, 5, 100);
  const h = clamp(bottom - top, 5, 100);
  return {
    shape,
    x_percent: r2(clamp(left + w * 0.5, 0, 100)),
    y_percent: r2(clamp(top + h * 0.5, 0, 100)),
    width_percent: r2(w),
    height_percent: r2(h),
    corner_radius_px: shape === 'rounded_rect' ? 14 : 0,
    feather_px: 0,
    invert: false,
  };
}

export function resizeMaskByHandle(
  orig: CompositionClipMask,
  handle: MaskResizeHandle,
  deltaLocalX: number,
  deltaLocalY: number,
  shiftKey: boolean,
): CompositionClipMask {
  const origLeft = orig.x_percent - orig.width_percent * 0.5;
  const origRight = orig.x_percent + orig.width_percent * 0.5;
  const origTop = orig.y_percent - orig.height_percent * 0.5;
  const origBottom = orig.y_percent + orig.height_percent * 0.5;

  let left = origLeft;
  let right = origRight;
  let top = origTop;
  let bottom = origBottom;

  if (handle.includes('w')) left += deltaLocalX;
  if (handle.includes('e')) right += deltaLocalX;
  if (handle.includes('n')) top += deltaLocalY;
  if (handle.includes('s')) bottom += deltaLocalY;

  if (shiftKey && (handle === 'nw' || handle === 'ne' || handle === 'se' || handle === 'sw')) {
    const origRatio = Math.max(0.1, orig.width_percent / Math.max(1, orig.height_percent));
    const nw = Math.max(4, right - left);
    const nh = nw / origRatio;
    if (handle.includes('n')) {
      top = bottom - nh;
    } else {
      bottom = top + nh;
    }
  }

  if (handle.includes('w')) left = clamp(left, 0, Math.min(96, origRight - 4));
  if (handle.includes('e')) right = clamp(right, Math.max(4, origLeft + 4), 100);
  if (handle.includes('n')) top = clamp(top, 0, Math.min(96, origBottom - 4));
  if (handle.includes('s')) bottom = clamp(bottom, Math.max(4, origTop + 4), 100);

  left = clamp(left, 0, 96);
  right = clamp(right, left + 4, 100);
  top = clamp(top, 0, 96);
  bottom = clamp(bottom, top + 4, 100);

  const width = clamp(right - left, 4, 100);
  const height = clamp(bottom - top, 4, 100);

  return {
    ...orig,
    x_percent: r2(clamp(left + width * 0.5, 0, 100)),
    y_percent: r2(clamp(top + height * 0.5, 0, 100)),
    width_percent: r2(width),
    height_percent: r2(height),
  };
}
