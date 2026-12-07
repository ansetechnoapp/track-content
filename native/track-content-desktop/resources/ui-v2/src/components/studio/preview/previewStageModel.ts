import type { ExtendedComposition } from '../../../lib/studio.svelte';
import type { GraphicClip, QuizClip, TextClip } from '../../../lib/types';
import {
  computeClipEffectsStyle,
  computeSlowZoomScale,
  fitModeForClip,
  isClipTrackLocked,
  renderCompositeFrameToPng,
} from './previewHelpers';
import {
  computeFittedMediaBaseSize,
  type ClipCanvasBox,
  type LiveTransformDraft,
} from './previewTransformHelpers';

export interface StageVisualLayer {
  kind: 'video' | 'image';
  clipId: string;
  trackId: string;
  trackIndex: number;
  path: string;
  startUs: number;
  durationUs: number;
  sourceInUs: number;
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
  stageScale: number;
  stageFrameEl: HTMLElement | null;
  videoRefs: Record<string, HTMLVideoElement>;
  activeVisualLayers: StageVisualLayer[];
  activeGraphics: GraphicClip[];
  activeTexts: TextClip[];
  activeQuizzes: QuizClip[];
  liveTransformDraft: LiveTransformDraft | null;
  evaluateProperty: (clipId: string, property: string, localTimeUs: number) => number;
  trackZIndex: (trackId: string) => number;
}): ClipCanvasBox[] {
  const {
    comp,
    playheadUs,
    stageScale,
    stageFrameEl,
    videoRefs,
    activeVisualLayers,
    activeGraphics,
    activeTexts,
    activeQuizzes,
    liveTransformDraft,
    evaluateProperty,
    trackZIndex,
  } = opts;
  const boxes: ClipCanvasBox[] = [];
  const safeScale = Math.max(0.01, stageScale);

  for (const layer of activeVisualLayers) {
    const localUs = Math.max(0, playheadUs - layer.startUs);
    const sx = resolveDraftNumber(
      liveTransformDraft,
      layer.clipId,
      'scaleX',
      evaluateProperty(layer.clipId, 'ScaleX', localUs),
    );
    const sy = resolveDraftNumber(
      liveTransformDraft,
      layer.clipId,
      'scaleY',
      evaluateProperty(layer.clipId, 'ScaleY', localUs),
    );
    const px = resolveDraftNumber(
      liveTransformDraft,
      layer.clipId,
      'posX',
      evaluateProperty(layer.clipId, 'PositionX', localUs),
    );
    const py = resolveDraftNumber(
      liveTransformDraft,
      layer.clipId,
      'posY',
      evaluateProperty(layer.clipId, 'PositionY', localUs),
    );
    const rot = resolveDraftNumber(
      liveTransformDraft,
      layer.clipId,
      'rotationDeg',
      evaluateProperty(layer.clipId, 'RotationDegrees', localUs),
    );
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
      zIndex: trackZIndex(layer.trackId),
    });
  }

  /**
   * Uses offsetWidth/offsetHeight (pre-transform CSS layout dimensions) so baseWidth/baseHeight
   * remain strictly invariant under CSS rotation, scale, and viewport zoom.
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
    const sx = resolveDraftNumber(
      liveTransformDraft,
      clipId,
      'scaleX',
      evaluateProperty(clipId, 'ScaleX', localUs),
    );
    const sy = resolveDraftNumber(
      liveTransformDraft,
      clipId,
      'scaleY',
      evaluateProperty(clipId, 'ScaleY', localUs),
    );
    const px = resolveDraftNumber(
      liveTransformDraft,
      clipId,
      'posX',
      evaluateProperty(clipId, 'PositionX', localUs),
    );
    const py = resolveDraftNumber(
      liveTransformDraft,
      clipId,
      'posY',
      evaluateProperty(clipId, 'PositionY', localUs),
    );
    const rot = resolveDraftNumber(
      liveTransformDraft,
      clipId,
      'rotationDeg',
      evaluateProperty(clipId, 'RotationDegrees', localUs),
    );
    const curXPct =
      liveTransformDraft?.clipId === clipId && liveTransformDraft.xPercent !== undefined
        ? liveTransformDraft.xPercent
        : xPct;
    const curYPct =
      liveTransformDraft?.clipId === clipId && liveTransformDraft.yPercent !== undefined
        ? liveTransformDraft.yPercent
        : yPct;
    const dom = stageFrameEl?.querySelector(`[data-clip-id="${clipId}"]`) as HTMLElement | null;
    const bw = dom && dom.offsetWidth > 4 ? dom.offsetWidth / safeScale : defW;
    const bh = dom && dom.offsetHeight > 4 ? dom.offsetHeight / safeScale : defH;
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
      zIndex: trackZIndex(trackId),
    });
  };

  for (const g of activeGraphics) {
    addOverlayBox(g.clip_id, g.track_id, 'graphic', g.start_us, g.x_percent, g.y_percent, 240, 60);
  }
  for (const tx of activeTexts) {
    addOverlayBox(tx.clip_id, tx.track_id, 'text', tx.start_us, tx.x_percent, tx.y_percent, 320, 80);
  }
  for (const q of activeQuizzes) {
    addOverlayBox(q.clip_id, q.track_id, 'quiz', q.start_us, 50, 50, Math.round(comp.width * 0.6), 110);
  }
  return boxes.sort((a, b) => a.zIndex - b.zIndex);
}

export function captureStageFramePng(opts: {
  comp: ExtendedComposition;
  stageFrameEl: HTMLElement;
  playheadUs: number;
  previewQuality: 'full' | 'half' | 'quarter';
  activeBgMode: string;
  activeBgColor: string;
  primaryVisual: StageVisualLayer | null;
  blurVideoEl: HTMLVideoElement | null;
  videoRefs: Record<string, HTMLVideoElement>;
  activeVisualLayers: StageVisualLayer[];
  activeGraphics: GraphicClip[];
  activeTexts: TextClip[];
  activeQuizzes: QuizClip[];
  maxVignette: number;
  evaluateProperty: (clipId: string, property: string, localTimeUs: number) => number;
}): string | null {
  const {
    comp,
    stageFrameEl,
    playheadUs,
    previewQuality,
    activeBgMode,
    activeBgColor,
    primaryVisual,
    blurVideoEl,
    videoRefs,
    activeVisualLayers,
    activeGraphics,
    activeTexts,
    activeQuizzes,
    maxVignette,
    evaluateProperty,
  } = opts;

  const solid =
    activeBgMode === 'solidcolor' || activeBgMode === 'solid_color' ? activeBgColor : null;
  const blurBgEl =
    activeBgMode === 'blur' && primaryVisual
      ? primaryVisual.kind === 'video'
        ? blurVideoEl
        : (stageFrameEl.querySelector('img.stage-layer-blur-bg') as HTMLImageElement | null)
      : null;

  return renderCompositeFrameToPng({
    comp,
    previewQuality,
    solidColor: solid,
    blurBgElement: blurBgEl,
    visualLayers: activeVisualLayers.map((layer) => {
      const localUs = Math.max(0, playheadUs - layer.startUs);
      const fx = computeClipEffectsStyle(comp, layer.clipId);
      const vars = comp.clip_visual_variations?.[layer.clipId];
      const cropScale = vars?.reframe_crop ? 1.04 : 1.0;
      const slowZoom = computeSlowZoomScale(comp, layer.clipId, localUs, layer.durationUs);
      const el =
        layer.kind === 'video'
          ? (videoRefs[layer.clipId] ?? null)
          : (stageFrameEl.querySelector(`img[data-clip-id="${layer.clipId}"]`) as HTMLImageElement | null);
      return {
        clipId: layer.clipId,
        kind: layer.kind,
        element: el,
        fitMode: fitModeForClip(comp, layer.clipId),
        posX: (evaluateProperty(layer.clipId, 'PositionX', localUs) / Math.max(1, comp.width)) * 100,
        posY: (evaluateProperty(layer.clipId, 'PositionY', localUs) / Math.max(1, comp.height)) * 100,
        scaleX: evaluateProperty(layer.clipId, 'ScaleX', localUs) * cropScale * slowZoom,
        scaleY: evaluateProperty(layer.clipId, 'ScaleY', localUs) * cropScale * slowZoom,
        rotationDeg: evaluateProperty(layer.clipId, 'RotationDegrees', localUs),
        opacity: evaluateProperty(layer.clipId, 'Opacity', localUs),
        flipX: Boolean(vars?.flip_horizontal),
        filter: fx.filter,
        mixBlendMode: fx.mixBlendMode,
      };
    }),
    graphicLayers: activeGraphics.map((g) => {
      const localUs = Math.max(0, playheadUs - g.start_us);
      return {
        clipId: g.clip_id,
        label: g.placeholder_label || '',
        xPercent: g.x_percent,
        yPercent: g.y_percent,
        colorHex: g.color_hex,
        style: g.box_style,
        posX: (evaluateProperty(g.clip_id, 'PositionX', localUs) / Math.max(1, comp.width)) * 100,
        posY: (evaluateProperty(g.clip_id, 'PositionY', localUs) / Math.max(1, comp.height)) * 100,
        scaleX: evaluateProperty(g.clip_id, 'ScaleX', localUs),
        scaleY: evaluateProperty(g.clip_id, 'ScaleY', localUs),
        rotationDeg: evaluateProperty(g.clip_id, 'RotationDegrees', localUs),
        opacity: evaluateProperty(g.clip_id, 'Opacity', localUs),
      };
    }),
    textLayers: activeTexts.map((tx) => {
      const localUs = Math.max(0, playheadUs - tx.start_us);
      return {
        clipId: tx.clip_id,
        text: tx.text,
        xPercent: tx.x_percent,
        yPercent: tx.y_percent,
        fontSizePx: tx.font_size_px,
        bold: tx.bold,
        colorHex: tx.color_hex,
        align: tx.alignment,
        style: tx.box_style,
        posX: (evaluateProperty(tx.clip_id, 'PositionX', localUs) / Math.max(1, comp.width)) * 100,
        posY: (evaluateProperty(tx.clip_id, 'PositionY', localUs) / Math.max(1, comp.height)) * 100,
        scaleX: evaluateProperty(tx.clip_id, 'ScaleX', localUs),
        scaleY: evaluateProperty(tx.clip_id, 'ScaleY', localUs),
        rotationDeg: evaluateProperty(tx.clip_id, 'RotationDegrees', localUs),
        opacity: evaluateProperty(tx.clip_id, 'Opacity', localUs),
      };
    }),
    quizLayers: activeQuizzes.map((q) => ({
      clipId: q.clip_id,
      question: q.draft?.question || 'Question du quiz',
      backgroundColor: q.background_color,
      accentColor: q.accent_color,
    })),
    vignetteIntensity: maxVignette,
  });
}
