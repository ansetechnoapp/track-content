import type { ExtendedComposition } from '../../../lib/studio.svelte';
import {
  evaluateEffectiveGradeAtTime,
  evaluateTransitionVisualAtTime,
  gradeSpecToCssFilter,
} from '../../../lib/studio/visualFxWebgl2';
import type { CompositionClipMask } from '../../../lib/types';
import { applyStageOverlayEvaluation, applyStageVisualEvaluation } from '../motion-workspace/motionStageHelpers';
import { applyCamera25dTransform, type LiveCamera25dPreview } from '../motion-workspace/motionSuperpowersHelpers';
import { computeClipEffectsStyle, computeSlowZoomScale } from './previewHelpers';
import { computeClipMaskCssParts, evaluateEffectiveClipTransform } from './previewVectorRig';
import { resolveDraftNumber, type StageVisualLayer } from './previewStageModel';
import type { LiveTransformDraft } from './previewTransformHelpers';

export type EvaluatePropertyFn = (clipId: string, prop: string, timeUs: number) => number;

export function isVideoLayerMuted(
  comp: ExtendedComposition | null,
  layer: StageVisualLayer,
  montageSoloMuted: boolean,
  mutedTrackIds: Set<string>,
  mutedSourceIds: Set<string>,
): boolean {
  return (
    montageSoloMuted ||
    mutedTrackIds.has(layer.trackId) ||
    mutedSourceIds.has(layer.clipId) ||
    Boolean(comp?.clip_visual_variations?.[layer.clipId]?.mute_source_audio)
  );
}

export function computeVideoTargetSec(playheadUs: number, startUs: number, sourceInUs: number, clipRate: number): number {
  return Math.max(0, ((playheadUs - startUs) * clipRate + sourceInUs) / 1_000_000);
}

interface BaseLayerParams {
  comp: ExtendedComposition | null;
  clipId: string;
  startUs: number;
  trackId: string;
  playheadUs: number;
  stageScale: number;
  liveTransformDraft: LiveTransformDraft | null;
  liveCamera25d: LiveCamera25dPreview | null;
  liveMaskOverride: { clipId: string; mask: CompositionClipMask } | null;
  evaluateProperty: EvaluatePropertyFn;
  trackZIndex: (trackId: string) => number;
}

function evalLayerBase(p: BaseLayerParams) {
  const localUs = Math.max(0, p.playheadUs - p.startUs);
  const eff = evaluateEffectiveClipTransform(p.comp, p.clipId, localUs, p.playheadUs, (id, prop, t) =>
    p.evaluateProperty(id, prop === 'Rotation' ? 'RotationDegrees' : prop, t),
  );
  const cam = p.liveCamera25d?.enabled ? applyCamera25dTransform(eff, p.trackId, p.liveCamera25d) : eff;
  const sx = resolveDraftNumber(p.liveTransformDraft, p.clipId, 'scaleX', cam.scaleX);
  const sy = resolveDraftNumber(p.liveTransformDraft, p.clipId, 'scaleY', cam.scaleY);
  const px = resolveDraftNumber(p.liveTransformDraft, p.clipId, 'posX', cam.posX) * p.stageScale;
  const py = resolveDraftNumber(p.liveTransformDraft, p.clipId, 'posY', cam.posY) * p.stageScale;
  const rot = resolveDraftNumber(p.liveTransformDraft, p.clipId, 'rotationDeg', cam.rotationDeg);
  const fx = computeClipEffectsStyle(p.comp, p.clipId);
  const mask = p.liveMaskOverride?.clipId === p.clipId ? p.liveMaskOverride.mask : p.comp?.clip_masks?.[p.clipId];
  const maskParts = computeClipMaskCssParts(mask);
  const mergedFilter = [fx.filter !== 'none' ? fx.filter : '', maskParts.extraFilter ?? ''].filter(Boolean).join(' ');
  const z = p.trackZIndex(p.trackId);
  const tail = `${fx.mixBlendMode !== 'normal' ? ` mix-blend-mode: ${fx.mixBlendMode};` : ''}${maskParts.css}`;
  return { localUs, sx, sy, px, py, rot, op: eff.opacity, z, mergedFilter, tail };
}

export interface ComputeVisualLayerStyleParams extends Omit<BaseLayerParams, 'clipId' | 'startUs' | 'trackId'> {
  layer: StageVisualLayer;
}

export function computeVisualLayerStyle(p: ComputeVisualLayerStyleParams): string {
  const b = evalLayerBase({ ...p, clipId: p.layer.clipId, startUs: p.layer.startUs, trackId: p.layer.trackId });
  const vars = p.comp?.clip_visual_variations?.[p.layer.clipId];
  const slowZoom = computeSlowZoomScale(p.comp, p.layer.clipId, b.localUs, p.layer.durationUs);
  const fxSx = b.sx * (vars?.flip_horizontal ? -1 : 1) * (vars?.reframe_crop ? 1.04 : 1.0) * slowZoom;
  const fxSy = b.sy * (vars?.reframe_crop ? 1.04 : 1.0) * slowZoom;
  const hasTx =
    Math.abs(b.px) > 0.01 || Math.abs(b.py) > 0.01 || Math.abs(b.rot) > 0.01 || Math.abs(fxSx - 1) > 0.001 || Math.abs(fxSy - 1) > 0.001;
  const txCss = hasTx ? ` transform: translate(${b.px}px, ${b.py}px) rotate(${b.rot}deg) scale(${fxSx}, ${fxSy});` : '';
  const opCss = b.op < 0.999 ? ` opacity: ${b.op};` : '';
  const grade = evaluateEffectiveGradeAtTime(p.comp, p.layer.clipId, p.playheadUs);
  const gradeCss = gradeSpecToCssFilter(grade);
  const tr = evaluateTransitionVisualAtTime(p.comp, p.layer.clipId, p.playheadUs);
  const trFilter = tr && tr.blurPx > 0.1 ? `blur(${tr.blurPx.toFixed(1)}px)` : '';
  const dipFilter =
    tr?.dipColor === '#000000' && tr.dipOpacity > 0.01
      ? `brightness(${(1 - tr.dipOpacity).toFixed(3)})`
      : tr?.dipColor === '#ffffff' && tr.dipOpacity > 0.01
        ? `brightness(${(1 + tr.dipOpacity * 3).toFixed(3)})`
        : '';
  const filterVal = [b.mergedFilter, gradeCss.filter, trFilter, dipFilter].filter(Boolean).join(' ');
  const fxFilterCss = filterVal ? ` filter: ${filterVal};` : '';
  const trOpCss = tr && tr.opacityMul < 0.999 ? ` opacity: ${(b.op * tr.opacityMul).toFixed(3)};` : opCss;
  const trClipCss = tr && tr.clipPath !== 'none' ? ` clip-path: ${tr.clipPath};` : '';
  const trTxCss =
    tr && (Math.abs(tr.translateXPct) > 0.01 || Math.abs(tr.scaleMul - 1) > 0.001)
      ? ` transform: translate(calc(${b.px}px + ${tr.translateXPct.toFixed(2)}%), ${b.py}px) rotate(${b.rot}deg) scale(${(fxSx * tr.scaleMul).toFixed(3)}, ${(fxSy * tr.scaleMul).toFixed(3)});`
      : txCss;
  return applyStageVisualEvaluation(
    p.comp,
    p.layer.clipId,
    b.z,
    p.playheadUs,
    p.stageScale,
    `z-index:${b.z};${trTxCss}${trOpCss}${fxFilterCss}${trClipCss}${b.tail}`,
  );
}

export type ComputeOverlayLayerStyleParams = BaseLayerParams;

export function computeOverlayLayerStyle(p: ComputeOverlayLayerStyleParams): string {
  const b = evalLayerBase(p);
  const overlayFilterCss = b.mergedFilter ? ` filter: ${b.mergedFilter};` : '';
  return applyStageOverlayEvaluation(
    p.comp,
    p.clipId,
    b.z,
    p.playheadUs,
    p.stageScale,
    `z-index:${b.z}; opacity:${b.op}; transform: translate(calc(-50% + ${b.px}px), calc(-50% + ${b.py}px)) rotate(${b.rot}deg) scale(${b.sx}, ${b.sy});${overlayFilterCss}${b.tail}`,
  );
}

export interface SyncPreviewVideoElementsParams {
  comp: ExtendedComposition | null;
  playheadUs: number;
  isPlaying: boolean;
  isSuspendedByExpanded: boolean;
  playbackRate: number;
  masterVolume: number;
  monitorDim: boolean;
  activeVisualLayers: StageVisualLayer[];
  primaryVisual: StageVisualLayer | null;
  videoRefs: Record<string, HTMLVideoElement>;
  blurVideoEl: HTMLVideoElement | null;
  isLayerMuted: (layer: StageVisualLayer) => boolean;
}

function syncVideoEl(el: HTMLVideoElement, targetSec: number, effRate: number, isPlaying: boolean) {
  if (Math.abs(el.playbackRate - effRate) > 0.001) el.playbackRate = effRate;
  const threshold = isPlaying ? 0.12 : 0.03;
  if (Math.abs(el.currentTime - targetSec) > threshold && !el.seeking && el.readyState >= 1) {
    try {
      el.currentTime = targetSec;
    } catch {
      // video metadata not loaded yet
    }
  }
  if (isPlaying && el.paused) {
    void el.play().catch(() => undefined);
  } else if (!isPlaying && !el.paused) {
    el.pause();
  }
}

export function syncPreviewVideoElements(p: SyncPreviewVideoElementsParams): void {
  if (p.isSuspendedByExpanded) {
    for (const el of Object.values(p.videoRefs)) {
      if (el && !el.paused) el.pause();
    }
    if (p.blurVideoEl && !p.blurVideoEl.paused) p.blurVideoEl.pause();
    return;
  }

  const masterVol = Math.max(0, Math.min(1, p.masterVolume * (p.monitorDim ? 0.2512 : 1.0)));

  for (const layer of p.activeVisualLayers) {
    if (layer.kind !== 'video') continue;
    const el = p.videoRefs[layer.clipId];
    if (!el) continue;
    const clipRate = p.comp?.video_playback_rates?.[layer.clipId] ?? 1.0;
    el.muted = p.isLayerMuted(layer);
    el.volume = masterVol;
    syncVideoEl(el, computeVideoTargetSec(p.playheadUs, layer.startUs, layer.sourceInUs, clipRate), Math.max(0.25, Math.min(4.0, clipRate * p.playbackRate)), p.isPlaying);
  }

  if (p.blurVideoEl && p.primaryVisual?.kind === 'video') {
    const clipRate = p.comp?.video_playback_rates?.[p.primaryVisual.clipId] ?? 1.0;
    syncVideoEl(
      p.blurVideoEl,
      computeVideoTargetSec(p.playheadUs, p.primaryVisual.startUs, p.primaryVisual.sourceInUs, clipRate),
      Math.max(0.25, Math.min(4.0, clipRate * p.playbackRate)),
      p.isPlaying,
    );
  }
}
