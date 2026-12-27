import type { ExtendedComposition } from '../../../lib/studio.svelte';
import type { GraphicClip, QuizClip, TextClip } from '../../../lib/types';
import type { StageMedia } from '../../../lib/scene-engine/gpuFrame';
import { fitModeForClip, trackZIndex } from '../../../lib/scene-engine/layerStyles';
import { evaluateAnimatedProperty, evaluateEffectiveClipTransform } from '../../../lib/scene-engine/stageEval';
import { isClipTrackLocked } from './previewHelpers';
import {
  computeFittedMediaBaseSize,
  type ClipCanvasBox,
  type LiveTransformDraft,
} from './previewTransformHelpers';

/** Média dessiné par la scène : même objet dans l’aperçu et à l’export. */
export type StageVisualLayer = StageMedia;

export function isActiveAtPlayhead(t: number, startUs: number, durationUs: number): boolean {
  if (durationUs <= 0) return false;
  return t >= startUs && t < startUs + durationUs;
}

export function resolveDraftNumber(
  draft: LiveTransformDraft | null,
  clipId: string,
  field: 'posX' | 'posY' | 'scaleX' | 'scaleY' | 'rotationDeg',
  fallback: number,
): number {
  return draft?.clipId === clipId && draft[field] !== undefined
    ? (draft[field] as number)
    : fallback;
}

export function buildStageCanvasBoxes(opts: {
  comp: ExtendedComposition;
  playheadUs: number;
  stageFrameEl: HTMLElement | null;
  videoRefs: Record<string, HTMLVideoElement>;
  activeVisualLayers: StageVisualLayer[];
  activeGraphics: GraphicClip[];
  activeTexts: TextClip[];
  activeQuizzes: QuizClip[];
  liveTransformDraft: LiveTransformDraft | null;
}): ClipCanvasBox[] {
  const {
    comp,
    playheadUs,
    stageFrameEl,
    videoRefs,
    activeVisualLayers,
    activeGraphics,
    activeTexts,
    activeQuizzes,
    liveTransformDraft,
  } = opts;
  const evaluateProperty = (id: string, prop: string, t: number) => evaluateAnimatedProperty(comp, id, prop, t);
  const boxes: ClipCanvasBox[] = [];

  for (const layer of activeVisualLayers) {
    if (layer.extended) continue;
    const localUs = Math.max(0, playheadUs - layer.startUs);
    const eff = evaluateEffectiveClipTransform(comp, layer.clipId, localUs, playheadUs, evaluateProperty);
    const sx = resolveDraftNumber(liveTransformDraft, layer.clipId, 'scaleX', eff.scaleX);
    const sy = resolveDraftNumber(liveTransformDraft, layer.clipId, 'scaleY', eff.scaleY);
    const px = resolveDraftNumber(liveTransformDraft, layer.clipId, 'posX', eff.posX);
    const py = resolveDraftNumber(liveTransformDraft, layer.clipId, 'posY', eff.posY);
    const rot = resolveDraftNumber(liveTransformDraft, layer.clipId, 'rotationDeg', eff.rotationDeg);
    const el =
      layer.kind === 'video'
        ? videoRefs[layer.clipId]
        : (stageFrameEl?.querySelector(`img[data-clip-id="${layer.clipId}"]`) as HTMLImageElement | null);
    const nw =
      el instanceof HTMLVideoElement
        ? el.videoWidth
        : el instanceof HTMLImageElement
          ? el.naturalWidth
          : 0;
    const nh =
      el instanceof HTMLVideoElement
        ? el.videoHeight
        : el instanceof HTMLImageElement
          ? el.naturalHeight
          : 0;
    const base = computeFittedMediaBaseSize(
      comp.width,
      comp.height,
      nw,
      nh,
      fitModeForClip(comp, layer.clipId),
    );
    boxes.push({
      clipId: layer.clipId,
      kind: layer.kind,
      centerX: comp.width / 2 + px,
      centerY: comp.height / 2 + py,
      width: base.width * Math.abs(sx),
      height: base.height * Math.abs(sy),
      baseWidth: base.width,
      baseHeight: base.height,
      rotationDeg: rot,
      scaleX: sx,
      scaleY: sy,
      posX: px,
      posY: py,
      locked: isClipTrackLocked(comp, layer.clipId),
      startUs: layer.startUs,
      zIndex: trackZIndex(comp, layer.trackId),
    });
  }

  /**
   * offsetWidth/offsetHeight sont déjà des pixels natifs : les calques vivent dans
   * `.stage-logical-root`, dont l’échelle est portée par un parent.
   */
  const addOverlayBox = (
    clipId: string,
    trackId: string,
    kind: 'text' | 'graphic' | 'quiz',
    startUs: number,
    xPct: number,
    yPct: number,
    defW: number,
    defH: number,
  ) => {
    const localUs = Math.max(0, playheadUs - startUs);
    const eff = evaluateEffectiveClipTransform(comp, clipId, localUs, playheadUs, evaluateProperty);
    const sx = resolveDraftNumber(liveTransformDraft, clipId, 'scaleX', eff.scaleX);
    const sy = resolveDraftNumber(liveTransformDraft, clipId, 'scaleY', eff.scaleY);
    const px = resolveDraftNumber(liveTransformDraft, clipId, 'posX', eff.posX);
    const py = resolveDraftNumber(liveTransformDraft, clipId, 'posY', eff.posY);
    const rot = resolveDraftNumber(liveTransformDraft, clipId, 'rotationDeg', eff.rotationDeg);
    const curXPct =
      liveTransformDraft?.clipId === clipId && liveTransformDraft.xPercent !== undefined
        ? liveTransformDraft.xPercent
        : xPct;
    const curYPct =
      liveTransformDraft?.clipId === clipId && liveTransformDraft.yPercent !== undefined
        ? liveTransformDraft.yPercent
        : yPct;
    const dom = stageFrameEl?.querySelector(`[data-clip-id="${clipId}"]`) as HTMLElement | null;
    const bw = dom && kind !== 'quiz' && dom.offsetWidth > 4 ? dom.offsetWidth : defW;
    const bh = dom && kind !== 'quiz' && dom.offsetHeight > 4 ? dom.offsetHeight : defH;
    boxes.push({
      clipId,
      kind,
      centerX: (curXPct / 100) * comp.width + px,
      centerY: (curYPct / 100) * comp.height + py,
      width: bw * Math.abs(sx),
      height: bh * Math.abs(sy),
      baseWidth: bw,
      baseHeight: bh,
      rotationDeg: rot,
      scaleX: sx,
      scaleY: sy,
      posX: px,
      posY: py,
      xPercent: curXPct,
      yPercent: curYPct,
      locked: isClipTrackLocked(comp, clipId),
      startUs,
      zIndex: trackZIndex(comp, trackId),
    });
  };

  for (const g of activeGraphics) {
    addOverlayBox(g.clip_id, g.track_id, 'graphic', g.start_us, g.x_percent, g.y_percent, 240, 60);
  }
  for (const tx of activeTexts) {
    addOverlayBox(tx.clip_id, tx.track_id, 'text', tx.start_us, tx.x_percent, tx.y_percent, 320, 80);
  }
  for (const q of activeQuizzes) {
    // La planche du quiz mesure 1080 × 1920 avant d’être ajustée au format.
    const fit = fitModeForClip(comp, q.clip_id) === 'cover' ? Math.max : Math.min;
    const scale = fit(comp.width / 1080, comp.height / 1920);
    addOverlayBox(q.clip_id, q.track_id, 'quiz', q.start_us, 50, 50, 1080 * scale, 1920 * scale);
  }
  return boxes.sort((a, b) => a.zIndex - b.zIndex);
}
