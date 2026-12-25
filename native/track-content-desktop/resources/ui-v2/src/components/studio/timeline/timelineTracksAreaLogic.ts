import { studioX5 } from '../../../lib/studio/studioX5.svelte';
import { studio, type ExtendedComposition, type UnifiedClipRef } from '../../../lib/studio.svelte';
import { timelineViewport } from '../../../lib/studio/timelineViewport.svelte';
import type { CanvasHitTarget, CanvasHitTargetKind } from './timelineCanvasTypes';
import type { ExternalDropPreview } from './timelineDrag';

export function attachTracksAreaScrollMetrics(
  inner: HTMLElement | null,
  onMetrics: (m: { viewportW: number; viewportH: number; scrollLeftPx: number; scrollTopPx: number }) => void,
): (() => void) | undefined {
  if (!inner) return undefined;
  const scrollEl = inner.closest('.tl-tracks-scroll') as HTMLElement | null;
  if (!scrollEl) return undefined;
  const sync = (): void => {
    const headW = (scrollEl.querySelector('.tl-headers') as HTMLElement | null)?.offsetWidth ?? 172;
    onMetrics({
      viewportW: Math.max(240, scrollEl.clientWidth - headW),
      viewportH: Math.max(100, scrollEl.clientHeight),
      scrollLeftPx: scrollEl.scrollLeft,
      scrollTopPx: scrollEl.scrollTop,
    });
    timelineViewport.setViewportWidth(scrollEl.clientWidth);
    timelineViewport.setScrollLeft(scrollEl.scrollLeft);
  };
  sync();
  const ro = new ResizeObserver(sync);
  ro.observe(scrollEl);
  scrollEl.addEventListener('scroll', sync, { passive: true });
  return () => { ro.disconnect(); scrollEl.removeEventListener('scroll', sync); };
}

export function resolveMontageCanvasClick(params: {
  comp: ExtendedComposition;
  target: CanvasHitTarget | null;
  event: PointerEvent;
  lanesInnerEl: HTMLElement | null;
  suppressNextClipClick: boolean;
  onConsumeSuppress: () => void;
  resetLiveSceneDoubleClick: () => void;
  handleLiveSceneDoubleClick: (comp: ExtendedComposition, clip: UnifiedClipRef, kind: CanvasHitTargetKind) => boolean;
  startLanePointerDown: (event: PointerEvent) => void;
  startClipPointer: (event: PointerEvent, clip: UnifiedClipRef, mode: 'move' | 'trim-left' | 'trim-right') => void;
  startFade: (drag: MontageFadeDragState) => void;
  snapWithGuide: (rawUs: number, bypassSnap: boolean, ignoreIds?: Set<string>) => { us: number; snapped: boolean; guideUs: number | null };
  clientXToUs: (clientX: number, containerEl: HTMLElement) => number;
}): void {
  const { target, event, lanesInnerEl, comp } = params;
  if (!target || target.kind === 'empty_track') {
    params.resetLiveSceneDoubleClick();
    if (studio.shareSelectionEnabled && lanesInnerEl) { params.startLanePointerDown(event); return; }
    if (target) studio.seek(target.timeUs);
    studio.selectClip(null);
    return;
  }
  const clip = target.clipId ? studio.allClips.find((c) => c.clipId === target.clipId) : null;
  if (!clip) return;
  if (target.kind === 'keyframe') { studio.selectClip(clip.clipId, false); studio.seek(target.timeUs); return; }
  if (studio.toolMode === 'split' && lanesInnerEl) {
    void studio.splitClipAtTime(clip.clipId, params.snapWithGuide(params.clientXToUs(event.clientX, lanesInnerEl), event.ctrlKey).us);
    return;
  }
  if (studio.linkPendingClipId && studio.linkPendingClipId !== clip.clipId) {
    const pending = studio.linkPendingClipId;
    studio.linkPendingClipId = null;
    studio.setSelection([pending, clip.clipId]);
    void studio.toggleLinkSelection(clip.clipId);
    return;
  }
  if (studio.shareSelectionEnabled) { studio.toggleShareClip(clip.clipId); return; }
  if (params.suppressNextClipClick) { params.onConsumeSuppress(); return; }
  if (params.handleLiveSceneDoubleClick(comp, clip, target.kind)) return;
  if ((target.kind === 'fade_in' || target.kind === 'fade_out') && clip.kind === 'audio') {
    const next = startMontageFadeDrag(comp, clip, target.kind, event.clientX);
    if (next) { studio.selectClip(clip.clipId, false); params.startFade(next); return; }
  }
  params.startClipPointer(event, clip, target.kind === 'trim_left' ? 'trim-left' : target.kind === 'trim_right' ? 'trim-right' : 'move');
}

export interface MontageFadeDragState {
  clipId: string;
  edge: 'in' | 'out';
  startX: number;
  durationUs: number;
  origInUs: number;
  origOutUs: number;
  nextInUs: number;
  nextOutUs: number;
}

export function startMontageFadeDrag(
  comp: ExtendedComposition,
  clip: UnifiedClipRef,
  kind: 'fade_in' | 'fade_out',
  clientX: number,
): MontageFadeDragState | null {
  const ac = comp.audio_clips.find((a) => a.clip_id === clip.clipId);
  if (!ac) return null;
  return {
    clipId: ac.clip_id,
    edge: kind === 'fade_in' ? 'in' : 'out',
    startX: clientX,
    durationUs: ac.duration_us,
    origInUs: ac.fade_in_us,
    origOutUs: ac.fade_out_us,
    nextInUs: ac.fade_in_us,
    nextOutUs: ac.fade_out_us,
  };
}

export function stepMontageFadeDrag(
  drag: MontageFadeDragState,
  clientX: number,
  pxPerSec: number,
): MontageFadeDragState {
  const deltaUs = Math.round(((clientX - drag.startX) / Math.max(1, pxPerSec)) * 1_000_000);
  if (drag.edge === 'in') {
    return {
      ...drag,
      nextInUs: Math.max(0, Math.min(drag.durationUs - drag.origOutUs, drag.origInUs + deltaUs)),
    };
  }
  return {
    ...drag,
    nextOutUs: Math.max(0, Math.min(drag.durationUs - drag.origInUs, drag.origOutUs - deltaUs)),
  };
}

export function buildFadeCommitPatch(drag: MontageFadeDragState): Record<string, number> | null {
  if (drag.edge === 'in' && drag.nextInUs !== drag.origInUs) return { fadeInUs: drag.nextInUs };
  if (drag.edge === 'out' && drag.nextOutUs !== drag.origOutUs) return { fadeOutUs: drag.nextOutUs };
  return null;
}

export function resolveExternalDropGhost(externalDrop: ExternalDropPreview | null) {
  if (!externalDrop || externalDrop.belowLast || !externalDrop.trackId || externalDrop.kind === 'effect') {
    return null;
  }
  return {
    trackId: externalDrop.trackId,
    startUs: externalDrop.startUs,
    durationUs: externalDrop.durationUs,
    label: externalDrop.label,
  };
}

export function handleMontageCanvasFxDrop(
  target: CanvasHitTarget | null,
  event: DragEvent,
  toggleEffectOnClip: (eff: string, clipId: string) => Promise<void>,
): boolean {
  const eff = event.dataTransfer?.getData('application/x-tc-effect');
  const trSlug = event.dataTransfer?.getData('application/x-tc-transition');
  const lutSlug = event.dataTransfer?.getData('application/x-tc-grade');
  if (!((eff || trSlug || lutSlug) && target?.clipId)) return false;
  event.preventDefault();
  if (eff) void toggleEffectOnClip(eff, target.clipId);
  else if (trSlug) void studioX5.setTransition(trSlug, undefined, target.clipId);
  else if (lutSlug) void studioX5.applyGrade({ lut_preset: lutSlug, intensity: 1 }, target.clipId);
  return true;
}
