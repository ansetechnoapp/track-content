import type { ExtendedComposition } from '../../../lib/studio.svelte';
import { normalizeAnimationProperty } from '../../../lib/studio/studioHelpers';

export type SocialMaskMode = 'none' | 'tiktok' | 'reels' | 'shorts';

export interface PreviewOverlayPrefs {
  gridThirds: boolean;
  safeZones16x9: boolean;
  socialMask9x16: SocialMaskMode;
  alphaCheckerboard: boolean;
  snapGuidesEnabled: boolean;
}

const OVERLAY_PREFS_KEY = 'tc_ui_v2_preview_guides_v1';

export const DEFAULT_PREVIEW_OVERLAY_PREFS: PreviewOverlayPrefs = {
  gridThirds: false,
  safeZones16x9: false,
  socialMask9x16: 'none',
  alphaCheckerboard: false,
  snapGuidesEnabled: true,
};

export function readPreviewOverlayPrefs(): PreviewOverlayPrefs {
  try {
    const raw = window.localStorage.getItem(OVERLAY_PREFS_KEY);
    if (!raw) return { ...DEFAULT_PREVIEW_OVERLAY_PREFS };
    const parsed = JSON.parse(raw) as Partial<PreviewOverlayPrefs>;
    const mask = parsed.socialMask9x16;
    return {
      gridThirds: Boolean(parsed.gridThirds),
      safeZones16x9: Boolean(parsed.safeZones16x9),
      socialMask9x16:
        mask === 'tiktok' || mask === 'reels' || mask === 'shorts' ? mask : 'none',
      alphaCheckerboard: Boolean(parsed.alphaCheckerboard),
      snapGuidesEnabled:
        typeof parsed.snapGuidesEnabled === 'boolean' ? parsed.snapGuidesEnabled : true,
    };
  } catch {
    return { ...DEFAULT_PREVIEW_OVERLAY_PREFS };
  }
}

export function writePreviewOverlayPrefs(prefs: PreviewOverlayPrefs): void {
  try {
    window.localStorage.setItem(OVERLAY_PREFS_KEY, JSON.stringify(prefs));
  } catch {
    // ignore storage errors
  }
}

export type TransformHandleKind =
  | 'nw'
  | 'n'
  | 'ne'
  | 'e'
  | 'se'
  | 's'
  | 'sw'
  | 'w'
  | 'rotate';

export interface LiveTransformDraft {
  clipId: string;
  kind: 'video' | 'image' | 'text' | 'graphic' | 'quiz';
  posX?: number;
  posY?: number;
  xPercent?: number;
  yPercent?: number;
  scaleX?: number;
  scaleY?: number;
  rotationDeg?: number;
}

export interface SnapGuideLine {
  orientation: 'vertical' | 'horizontal';
  percent: number;
  kind: 'center' | 'third' | 'edge' | 'layer';
}

export interface ClipCanvasBox {
  clipId: string;
  kind: 'video' | 'image' | 'text' | 'graphic' | 'quiz';
  centerX: number;
  centerY: number;
  width: number;
  height: number;
  baseWidth: number;
  baseHeight: number;
  rotationDeg: number;
  scaleX: number;
  scaleY: number;
  posX: number;
  posY: number;
  xPercent?: number;
  yPercent?: number;
  locked: boolean;
  startUs: number;
  zIndex: number;
}

export function hasPositionKeyframes(comp: ExtendedComposition | null, clipId: string): boolean {
  if (!comp?.keyframes?.length || !clipId) return false;
  return comp.keyframes.some((k) => {
    if (k.clip_id !== clipId) return false;
    const p = normalizeAnimationProperty(k.property);
    return p === 'position_x' || p === 'position_y';
  });
}

export function computeClipCurrentFrame(playheadUs: number, clipStartUs: number, fps: number): number {
  return Math.max(0, Math.round((Math.max(0, playheadUs - clipStartUs) / 1_000_000) * Math.max(1, fps)));
}

export function computeFittedMediaBaseSize(
  compWidth: number,
  compHeight: number,
  naturalWidth: number,
  naturalHeight: number,
  fitMode: 'contain' | 'cover',
): { width: number; height: number } {
  if (naturalWidth <= 0 || naturalHeight <= 0 || fitMode === 'cover') {
    return { width: compWidth, height: compHeight };
  }
  const s = Math.min(compWidth / naturalWidth, compHeight / naturalHeight);
  return { width: naturalWidth * s, height: naturalHeight * s };
}

export function computeSnappedPosition(opts: {
  rawCenterX: number;
  rawCenterY: number;
  boxWidth: number;
  boxHeight: number;
  compWidth: number;
  compHeight: number;
  otherBoxes: Array<{ centerX: number; centerY: number; width: number; height: number }>;
  enabled: boolean;
  thresholdCompPx?: number;
}): { centerX: number; centerY: number; guides: SnapGuideLine[] } {
  const { rawCenterX, rawCenterY, boxWidth, boxHeight, compWidth, compHeight, otherBoxes, enabled } = opts;
  if (!enabled) {
    return { centerX: rawCenterX, centerY: rawCenterY, guides: [] };
  }
  const threshold = opts.thresholdCompPx ?? Math.max(8, Math.round(Math.min(compWidth, compHeight) * 0.012));

  const xTargets: Array<{ value: number; kind: SnapGuideLine['kind'] }> = [
    { value: compWidth * 0.5, kind: 'center' },
    { value: compWidth / 3, kind: 'third' },
    { value: (compWidth * 2) / 3, kind: 'third' },
    { value: 0, kind: 'edge' },
    { value: compWidth, kind: 'edge' },
  ];
  const yTargets: Array<{ value: number; kind: SnapGuideLine['kind'] }> = [
    { value: compHeight * 0.5, kind: 'center' },
    { value: compHeight / 3, kind: 'third' },
    { value: (compHeight * 2) / 3, kind: 'third' },
    { value: 0, kind: 'edge' },
    { value: compHeight, kind: 'edge' },
  ];

  for (const other of otherBoxes) {
    xTargets.push(
      { value: other.centerX, kind: 'layer' },
      { value: other.centerX - other.width / 2, kind: 'layer' },
      { value: other.centerX + other.width / 2, kind: 'layer' },
    );
    yTargets.push(
      { value: other.centerY, kind: 'layer' },
      { value: other.centerY - other.height / 2, kind: 'layer' },
      { value: other.centerY + other.height / 2, kind: 'layer' },
    );
  }

  let bestDx = Infinity;
  let snappedX = rawCenterX;
  let guideX: SnapGuideLine | null = null;
  const xPoints = [0, -boxWidth / 2, boxWidth / 2];

  for (const offset of xPoints) {
    const pt = rawCenterX + offset;
    for (const target of xTargets) {
      const dist = Math.abs(pt - target.value);
      if (dist <= threshold && dist < bestDx) {
        bestDx = dist;
        snappedX = target.value - offset;
        guideX = {
          orientation: 'vertical',
          percent: (target.value / Math.max(1, compWidth)) * 100,
          kind: target.kind,
        };
      }
    }
  }

  let bestDy = Infinity;
  let snappedY = rawCenterY;
  let guideY: SnapGuideLine | null = null;
  const yPoints = [0, -boxHeight / 2, boxHeight / 2];

  for (const offset of yPoints) {
    const pt = rawCenterY + offset;
    for (const target of yTargets) {
      const dist = Math.abs(pt - target.value);
      if (dist <= threshold && dist < bestDy) {
        bestDy = dist;
        snappedY = target.value - offset;
        guideY = {
          orientation: 'horizontal',
          percent: (target.value / Math.max(1, compHeight)) * 100,
          kind: target.kind,
        };
      }
    }
  }

  const guides: SnapGuideLine[] = [];
  if (guideX) guides.push(guideX);
  if (guideY) guides.push(guideY);
  return { centerX: snappedX, centerY: snappedY, guides };
}

export function computeHandleResize(opts: {
  handle: Exclude<TransformHandleKind, 'rotate'>;
  dxComp: number;
  dyComp: number;
  startScaleX: number;
  startScaleY: number;
  startPosX: number;
  startPosY: number;
  baseWidth: number;
  baseHeight: number;
  rotationDeg: number;
  lockAspect: boolean;
  centered?: boolean;
}): { scaleX: number; scaleY: number; posX: number; posY: number; shiftCompX: number; shiftCompY: number } {
  const {
    handle,
    dxComp,
    dyComp,
    startScaleX,
    startScaleY,
    startPosX,
    startPosY,
    baseWidth,
    baseHeight,
    rotationDeg,
    lockAspect,
    centered = false,
  } = opts;
  const rad = (-rotationDeg * Math.PI) / 180;
  const localDx = dxComp * Math.cos(rad) - dyComp * Math.sin(rad);
  const localDy = dxComp * Math.sin(rad) + dyComp * Math.cos(rad);

  const sxSign = handle.includes('e') ? 1 : handle.includes('w') ? -1 : 0;
  const sySign = handle.includes('s') ? 1 : handle.includes('n') ? -1 : 0;
  const mult = centered ? 2 : 1;

  let nextScaleX =
    sxSign !== 0 ? startScaleX + (mult * sxSign * localDx) / Math.max(1, baseWidth) : startScaleX;
  let nextScaleY =
    sySign !== 0 ? startScaleY + (mult * sySign * localDy) / Math.max(1, baseHeight) : startScaleY;

  if (lockAspect && sxSign !== 0 && sySign !== 0) {
    const ratio = startScaleY / Math.max(0.01, startScaleX);
    if (Math.abs(nextScaleX - startScaleX) >= Math.abs(nextScaleY - startScaleY)) {
      nextScaleY = nextScaleX * ratio;
    } else {
      nextScaleX = nextScaleY / Math.max(0.01, ratio);
    }
    if (nextScaleX < 0.08) {
      nextScaleX = 0.08;
      nextScaleY = nextScaleX * ratio;
    } else if (nextScaleX > 10.0) {
      nextScaleX = 10.0;
      nextScaleY = nextScaleX * ratio;
    }
    if (nextScaleY < 0.08) {
      nextScaleY = 0.08;
      nextScaleX = nextScaleY / Math.max(0.01, ratio);
    } else if (nextScaleY > 10.0) {
      nextScaleY = 10.0;
      nextScaleX = nextScaleY / Math.max(0.01, ratio);
    }
  } else {
    nextScaleX = Math.max(0.08, Math.min(10.0, nextScaleX));
    nextScaleY = Math.max(0.08, Math.min(10.0, nextScaleY));
  }

  const round3 = (v: number) => Math.round(Math.max(0.08, Math.min(10.0, v)) * 1000) / 1000;
  const scaleX = round3(nextScaleX);
  const scaleY = round3(nextScaleY);

  const shiftLocalX = centered ? 0 : (sxSign * (scaleX - startScaleX) * baseWidth) / 2;
  const shiftLocalY = centered ? 0 : (sySign * (scaleY - startScaleY) * baseHeight) / 2;
  const fwdRad = (rotationDeg * Math.PI) / 180;
  const shiftCompX = shiftLocalX * Math.cos(fwdRad) - shiftLocalY * Math.sin(fwdRad);
  const shiftCompY = shiftLocalX * Math.sin(fwdRad) + shiftLocalY * Math.cos(fwdRad);

  return {
    scaleX,
    scaleY,
    posX: Math.round(startPosX + shiftCompX),
    posY: Math.round(startPosY + shiftCompY),
    shiftCompX,
    shiftCompY,
  };
}

export function computeRotationDegrees(opts: {
  pointerX: number;
  pointerY: number;
  centerScreenX: number;
  centerScreenY: number;
  startAngleRad: number;
  startRotationDeg: number;
  snap15: boolean;
}): number {
  const curRad = Math.atan2(opts.pointerY - opts.centerScreenY, opts.pointerX - opts.centerScreenX);
  let deg = opts.startRotationDeg + ((curRad - opts.startAngleRad) * 180) / Math.PI;
  while (deg > 180) deg -= 360;
  while (deg < -180) deg += 360;
  if (opts.snap15) {
    deg = Math.round(deg / 15) * 15;
  } else {
    deg = Math.round(deg * 10) / 10;
  }
  return deg;
}

export const ZOOM_PRESETS = ['fit', 0.25, 0.5, 1, 1.5, 2] as const;
export type ViewportZoomValue = 'fit' | number;

export function formatZoomLabel(zoom: ViewportZoomValue): string {
  return zoom === 'fit' ? 'Zoom auto' : `${Math.round(zoom * 100)} %`;
}
