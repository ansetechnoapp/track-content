import { normalizeAnimationProperty } from '../../../lib/studio/studioHelpers';
import type { Composition } from '../../../lib/types';

export interface MotionPathKeyPoint {
  frame: number;
  timeUs: number;
  posX: number;
  posY: number;
  canvasX: number;
  canvasY: number;
  hasX: boolean;
  hasY: boolean;
}

export interface MotionPathData {
  clipId: string;
  startUs: number;
  fps: number;
  baseCenterX: number;
  baseCenterY: number;
  keyPoints: MotionPathKeyPoint[];
  samplePoints: Array<{ canvasX: number; canvasY: number }>;
}

function resolveBaseCenter(comp: Composition, clipId: string): { x: number; y: number; startUs: number } {
  const cw = Math.max(1, comp.width);
  const ch = Math.max(1, comp.height);
  const txt = comp.text_clips.find((c) => c.clip_id === clipId);
  if (txt) {
    return { x: (txt.x_percent / 100) * cw, y: (txt.y_percent / 100) * ch, startUs: txt.start_us };
  }
  const gfx = comp.graphic_clips.find((c) => c.clip_id === clipId);
  if (gfx) {
    return { x: (gfx.x_percent / 100) * cw, y: (gfx.y_percent / 100) * ch, startUs: gfx.start_us };
  }
  const vid = comp.video_clips.find((c) => c.clip_id === clipId);
  if (vid) return { x: cw * 0.5, y: ch * 0.5, startUs: vid.start_us };
  const img = comp.image_clips.find((c) => c.clip_id === clipId);
  if (img) return { x: cw * 0.5, y: ch * 0.5, startUs: img.start_us };
  const quiz = comp.quiz_clips.find((c) => c.clip_id === clipId);
  if (quiz) return { x: cw * 0.5, y: ch * 0.5, startUs: quiz.start_us };
  const grp = (comp.transform_groups ?? []).find((g) => g.group_id === clipId);
  if (grp) {
    let minStart = Infinity;
    for (const mid of grp.member_clip_ids) {
      const m =
        comp.video_clips.find((c) => c.clip_id === mid) ??
        comp.image_clips.find((c) => c.clip_id === mid) ??
        comp.text_clips.find((c) => c.clip_id === mid) ??
        comp.graphic_clips.find((c) => c.clip_id === mid) ??
        comp.quiz_clips.find((c) => c.clip_id === mid);
      if (m) minStart = Math.min(minStart, m.start_us);
    }
    return { x: cw * 0.5, y: ch * 0.5, startUs: minStart < Infinity ? minStart : 0 };
  }
  return { x: cw * 0.5, y: ch * 0.5, startUs: 0 };
}

export type MotionPathComp = Composition & {
  fps?: number;
  keyframes?: Array<{ clip_id: string; frame: number; property: string; interpolation?: unknown }>;
};

export function buildSpatialMotionPath(opts: {
  comp: MotionPathComp;
  clipId: string;
  evaluateProperty: (id: string, prop: string, localUs: number) => number;
  liveOverride?: { frame: number; posX: number; posY: number } | null;
}): MotionPathData | null {
  const { comp, clipId, evaluateProperty, liveOverride } = opts;
  const kfs = (comp.keyframes ?? []).filter((k) => {
    if (k.clip_id !== clipId) return false;
    const p = normalizeAnimationProperty(k.property);
    return p === 'position_x' || p === 'position_y';
  });

  const frameSet = new Set<number>();
  const hasXFrames = new Set<number>();
  const hasYFrames = new Set<number>();
  for (const k of kfs) {
    frameSet.add(k.frame);
    const p = normalizeAnimationProperty(k.property);
    if (p === 'position_x') hasXFrames.add(k.frame);
    if (p === 'position_y') hasYFrames.add(k.frame);
  }
  const frames = Array.from(frameSet).sort((a, b) => a - b);
  if (frames.length < 2) return null;

  const fps = comp.fps_num > 0 && comp.fps_den > 0 ? comp.fps_num / comp.fps_den : 30;
  const cw = Math.max(1, comp.width);
  const ch = Math.max(1, comp.height);
  const base = resolveBaseCenter(comp, clipId);

  const keyPoints: MotionPathKeyPoint[] = frames.map((frame) => {
    const timeUs = Math.round((frame / fps) * 1_000_000);
    const isLive = liveOverride && liveOverride.frame === frame;
    const posX = isLive ? liveOverride.posX : evaluateProperty(clipId, 'PositionX', timeUs);
    const posY = isLive ? liveOverride.posY : evaluateProperty(clipId, 'PositionY', timeUs);
    return {
      frame,
      timeUs,
      posX,
      posY,
      canvasX: ((base.x + posX) / cw) * 100,
      canvasY: ((base.y + posY) / ch) * 100,
      hasX: hasXFrames.has(frame),
      hasY: hasYFrames.has(frame),
    };
  });

  const firstFrame = frames[0];
  const lastFrame = frames[frames.length - 1];
  const firstUs = Math.round((firstFrame / fps) * 1_000_000);
  const lastUs = Math.round((lastFrame / fps) * 1_000_000);
  const n = Math.min(72, Math.max(16, lastFrame - firstFrame));
  const samplePoints: Array<{ canvasX: number; canvasY: number }> = [];

  for (let i = 0; i <= n; i += 1) {
    const ratio = n > 0 ? i / n : 0;
    const t = firstUs + ratio * (lastUs - firstUs);
    const fExact = firstFrame + ratio * (lastFrame - firstFrame);
    let posX = evaluateProperty(clipId, 'PositionX', t);
    let posY = evaluateProperty(clipId, 'PositionY', t);

    if (liveOverride) {
      const idx = keyPoints.findIndex((kp) => kp.frame === liveOverride.frame);
      if (idx >= 0) {
        const prev = idx > 0 ? keyPoints[idx - 1] : null;
        const curr = keyPoints[idx];
        const next = idx < keyPoints.length - 1 ? keyPoints[idx + 1] : null;
        if (prev && fExact >= prev.frame && fExact <= curr.frame) {
          const u = (fExact - prev.frame) / Math.max(0.001, curr.frame - prev.frame);
          posX = prev.posX + (curr.posX - prev.posX) * u;
          posY = prev.posY + (curr.posY - prev.posY) * u;
        } else if (next && fExact >= curr.frame && fExact <= next.frame) {
          const u = (fExact - curr.frame) / Math.max(0.001, next.frame - curr.frame);
          posX = curr.posX + (next.posX - curr.posX) * u;
          posY = curr.posY + (next.posY - curr.posY) * u;
        }
      }
    }

    samplePoints.push({
      canvasX: ((base.x + posX) / cw) * 100,
      canvasY: ((base.y + posY) / ch) * 100,
    });
  }

  return {
    clipId,
    startUs: base.startUs,
    fps,
    baseCenterX: base.x,
    baseCenterY: base.y,
    keyPoints,
    samplePoints,
  };
}
