import type { ExtendedComposition } from '../../../lib/studio.svelte';
import type { AdjustTransform } from '../../../lib/scene-engine/layerStyles';
import { applyCamera25dTransform, type LiveCamera25dPreview } from '../motion-workspace/motionSuperpowersHelpers';
import type { StageVisualLayer } from './previewStageModel';
import type { LiveTransformDraft } from './previewTransformHelpers';

export function isVideoLayerMuted(
  comp: ExtendedComposition | null,
  layer: StageVisualLayer,
  montageSoloMuted: boolean,
  mutedTrackIds: Set<string>,
  mutedSourceIds: Set<string>,
): boolean {
  return (
    // Un plan prolongé par une transition reste visible, jamais audible.
    layer.extended ||
    montageSoloMuted ||
    mutedTrackIds.has(layer.trackId) ||
    mutedSourceIds.has(layer.clipId) ||
    Boolean(comp?.clip_visual_variations?.[layer.clipId]?.mute_source_audio)
  );
}

export function computeVideoTargetSec(playheadUs: number, startUs: number, sourceInUs: number, clipRate: number): number {
  return Math.max(0, ((playheadUs - startUs) * clipRate + sourceInUs) / 1_000_000);
}

/** Retouches en cours (poignées, caméra d’essai) superposées à la composition enregistrée. */
export function previewAdjust(draft: LiveTransformDraft | null, camera: LiveCamera25dPreview | null): AdjustTransform {
  return (transform, clipId, trackId) => {
    const base = camera?.enabled ? { ...transform, ...applyCamera25dTransform(transform, trackId, camera) } : transform;
    if (draft?.clipId !== clipId) return base;
    return {
      ...base,
      posX: draft.posX ?? base.posX,
      posY: draft.posY ?? base.posY,
      scaleX: draft.scaleX ?? base.scaleX,
      scaleY: draft.scaleY ?? base.scaleY,
      rotationDeg: draft.rotationDeg ?? base.rotationDeg,
    };
  };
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
