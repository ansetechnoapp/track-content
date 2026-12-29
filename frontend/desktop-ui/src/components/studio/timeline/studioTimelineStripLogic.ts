import { flushSync } from 'svelte';
import { bridge } from '../../../lib/ipc';
import { studio, type ExtendedComposition, type UnifiedClipRef } from '../../../lib/studio.svelte';
import { motionCraftLive } from '../../../lib/studio/motionCraftLive.svelte';
import { TIMELINE_MAX_PX_PER_SEC, TIMELINE_MIN_PX_PER_SEC } from '../../../lib/studio/timelineViewport.svelte';
import { computeWheelZoomFactor, isZoomWheelGesture, normalizeWheelDelta } from '../../../lib/timelineWheel';
import { clipOverlapsRange, sourceLimitForClip } from './timelineHelpers';
import { getCachedVideoThumb, getCachedWaveform, requestAudioWaveform, requestVideoThumb } from './timelineMediaVisuals';
import {
  buildDragOrigins,
  canExternalDragCreateTrack,
  defaultExternalDropLabel,
  detectExternalDragKind,
  expandMovingClipIds,
  type ClipDragState,
  type ExternalDragKind,
  type ExternalDropPreview,
} from './timelineDrag';

/** Limite de source pour trim-left/trim-right : une LiveScene peut s'étirer jusqu'à 20 s (recalculée à l'export). */
export function resolveClipSourceLimitUs(
  clipId: string,
  allClips: UnifiedClipRef[],
  comp: ExtendedComposition | null,
): number | null {
  const recipes = (comp as (ExtendedComposition & { motion_craft_recipes?: Record<string, unknown> }) | null)
    ?.motion_craft_recipes;
  if (motionCraftLive.isKnownLiveSceneClip(clipId) || Boolean(recipes?.[clipId])) {
    return 20_000_000;
  }
  return sourceLimitForClip(clipId, allClips, comp?.assets ?? []);
}

export function computeEmptyHiddenTrackIds(
  hideEmptyTracks: boolean,
  comp: ExtendedComposition | null,
  allClips: UnifiedClipRef[],
  baseHiddenTrackIds: Set<string>,
): Set<string> {
  const out = new Set<string>();
  if (!hideEmptyTracks || !comp) return out;
  const occupied = new Set<string>();
  for (const c of allClips) occupied.add(c.trackId);
  for (const seq of comp.image_sequencers ?? []) occupied.add(seq.track_id);
  const visible = comp.tracks.filter((t) => !baseHiddenTrackIds.has(t.track_id));
  for (const t of visible) if (!occupied.has(t.track_id)) out.add(t.track_id);
  if (out.size >= visible.length && visible.length > 0) out.delete(visible[0].track_id);
  return out;
}

export function mergeTrackIdSets(a: Set<string>, b: Set<string>): Set<string> {
  if (b.size === 0) return a;
  const merged = new Set(a);
  for (const id of b) merged.add(id);
  return merged;
}

export function alignUsToCompFrame(rawUs: number, comp: ExtendedComposition | null, durationUs: number): number {
  const num = comp && comp.fps_num > 0 ? comp.fps_num : 30;
  const den = comp && comp.fps_den > 0 ? comp.fps_den : 1;
  const frameUs = (1_000_000 * den) / num;
  const clamped = Math.max(0, Math.min(durationUs, rawUs));
  return Math.max(0, Math.min(durationUs, Math.round(Math.round(clamped / frameUs) * frameUs)));
}

export function prefetchClipMediaVisuals(params: {
  allClips: UnifiedClipRef[];
  clipAssetPath: (clip: UnifiedClipRef) => string | null;
  clipAssetDurationUs?: (clip: UnifiedClipRef) => number;
  audioWaveforms: Record<string, number[]>;
  videoThumbs: Record<string, string>;
  onWaveform: (path: string, peaks: number[]) => void;
  onThumb: (path: string, dataUrl: string) => void;
}): void {
  const { allClips, clipAssetPath, clipAssetDurationUs, audioWaveforms, videoThumbs, onWaveform, onThumb } = params;
  for (const clip of allClips) {
    const path = clipAssetPath(clip);
    if (!path) continue;
    if (clip.kind === 'audio') {
      const cached = getCachedWaveform(path);
      if (cached && !audioWaveforms[path]) onWaveform(path, cached);
      else if (!cached) {
        const assetDur = clipAssetDurationUs ? clipAssetDurationUs(clip) : 0;
        requestAudioWaveform(path, bridge.mediaUrl(path), onWaveform, assetDur > 0 ? assetDur : clip.durationUs);
      }
    } else if (clip.kind === 'video') {
      const cached = getCachedVideoThumb(path);
      if (cached && !videoThumbs[path]) onThumb(path, cached);
      else if (!cached) requestVideoThumb(path, bridge.mediaUrl(path), onThumb);
    }
  }
}

export function resolveEffectiveTrackForClip(clip: UnifiedClipRef, clipDrag: ClipDragState | null): string {
  if (!clipDrag || clipDrag.mode !== 'move' || !clipDrag.movingClipIds.includes(clip.clipId)) return clip.trackId;
  const origin = clipDrag.origins[clip.clipId];
  if (origin && origin.trackId === clipDrag.origTrackId) {
    return clipDrag.createTrackOnDrop ? '__creating_new_track__' : clipDrag.previewTrackId;
  }
  return origin?.trackId ?? clip.trackId;
}

export function resolveEffectiveBoundsForClip(clip: UnifiedClipRef, clipDrag: ClipDragState | null): { startUs: number; durationUs: number; dragging: boolean } {
  if (!clipDrag || !clipDrag.movingClipIds.includes(clip.clipId)) {
    return { startUs: clip.startUs, durationUs: clip.durationUs, dragging: false };
  }
  if (clipDrag.mode === 'move') {
    const origin = clipDrag.origins[clip.clipId];
    return { startUs: Math.max(0, (origin?.startUs ?? clip.startUs) + clipDrag.deltaUs), durationUs: origin?.durationUs ?? clip.durationUs, dragging: clipDrag.moved };
  }
  return { startUs: clipDrag.previewStartUs, durationUs: clipDrag.previewDurationUs, dragging: clipDrag.moved };
}

export function buildNewTrackMovingGhosts(createTrackDropActive: boolean, clipDrag: ClipDragState | null, allClips: UnifiedClipRef[]): Array<{ clipId: string; startUs: number; durationUs: number; label: string }> {
  if (!createTrackDropActive || !clipDrag || clipDrag.mode !== 'move' || !clipDrag.createTrackOnDrop) return [];
  return clipDrag.movingClipIds
    .map((id) => {
      const origin = clipDrag.origins[id];
      const clip = allClips.find((c) => c.clipId === id);
      if (!origin || !clip || origin.trackId !== clipDrag.origTrackId) return null;
      return { clipId: id, startUs: Math.max(0, origin.startUs + clipDrag.deltaUs), durationUs: origin.durationUs, label: clip.label };
    })
    .filter((item): item is { clipId: string; startUs: number; durationUs: number; label: string } => item !== null);
}

export function computeWorkAreaSummary(
  displayedWorkArea: { inUs: number | null; outUs: number | null; trackIds: string[] | null },
  allClips: UnifiedClipRef[],
  comp: ExtendedComposition | null,
  fps: number,
) {
  const durationUs =
    displayedWorkArea.inUs !== null && displayedWorkArea.outUs !== null && displayedWorkArea.outUs > displayedWorkArea.inUs
      ? displayedWorkArea.outUs - displayedWorkArea.inUs
      : null;
  const bounds =
    durationUs !== null && displayedWorkArea.inUs !== null && displayedWorkArea.outUs !== null
      ? { startUs: displayedWorkArea.inUs, endUs: displayedWorkArea.outUs, scope: displayedWorkArea.trackIds }
      : null;
  const ids = displayedWorkArea.trackIds;
  const scopeLabel = !ids
    ? 'Toutes les pistes'
    : ids.length === 1
      ? (comp?.tracks.find((t) => t.track_id === ids[0])?.name ?? '1 piste')
      : `${ids.length} pistes`;
  return {
    durationUs,
    frameCount: durationUs === null ? null : Math.max(1, Math.round((durationUs / 1_000_000) * fps)),
    scopeLabel,
    canAnimateStill: Boolean(bounds && allClips.some((c) => (c.kind === 'image' || c.kind === 'graphic' || c.kind === 'text') && clipOverlapsRange(c, bounds.startUs, bounds.endUs, bounds.scope))),
    canFindBroll: Boolean(bounds && allClips.some((c) => c.kind === 'video' && clipOverlapsRange(c, bounds.startUs, bounds.endUs, bounds.scope))),
    canCutAudio: Boolean(bounds && allClips.some((c) => c.kind === 'audio' && clipOverlapsRange(c, bounds.startUs, bounds.endUs, bounds.scope))),
    canSubrender: durationUs !== null && durationUs >= 1_000_000 && durationUs <= 30_000_000,
  };
}

export function createInitialClipDrag(params: {
  ev: PointerEvent;
  clip: UnifiedClipRef;
  mode: 'move' | 'trim-left' | 'trim-right';
  selectedClipIds: string[];
  linkedGroups: string[][];
  allClips: UnifiedClipRef[];
  lockedTrackIds: Set<string>;
  scrollLeft: number;
}): { drag: ClipDragState | null; lockedLinked: boolean; wasAlreadySelected: boolean } {
  const { ev, clip, mode, selectedClipIds, linkedGroups, allClips, lockedTrackIds, scrollLeft } = params;
  const movingClipIds =
    mode === 'move' && !ev.altKey
      ? expandMovingClipIds(clip.clipId, selectedClipIds, linkedGroups)
      : [clip.clipId];
  const origins = buildDragOrigins(movingClipIds, allClips);
  if (Object.values(origins).some((o) => lockedTrackIds.has(o.trackId))) {
    return { drag: null, lockedLinked: true, wasAlreadySelected: false };
  }
  const wasAlreadySelected = selectedClipIds.includes(clip.clipId);
  return {
    lockedLinked: false,
    wasAlreadySelected,
    drag: {
      clipId: clip.clipId, movingClipIds, origins, mode, origStartUs: clip.startUs, origDurationUs: clip.durationUs,
      origSourceInUs: clip.sourceInUs ?? 0, hasSourceIn: clip.sourceInUs !== undefined, origTrackId: clip.trackId,
      previewTrackId: clip.trackId, createTrackOnDrop: false, movingIsAudio: clip.kind === 'audio',
      insertTrackAtIndex: null, willAutoStack: false, targetTrackIncompatible: false,
      startClientX: ev.clientX, startClientY: ev.clientY, startScrollLeft: scrollLeft,
      deltaUs: 0, previewStartUs: clip.startUs, previewDurationUs: clip.durationUs, previewSourceInUs: clip.sourceInUs ?? 0,
      moved: false, pointerX: ev.clientX, pointerY: ev.clientY, collision: false, targetTrackLocked: false,
      snapGuideUs: null, pointerId: ev.pointerId, ctrlKey: ev.ctrlKey, shiftKey: ev.shiftKey, altKey: ev.altKey, wasAlreadySelected,
    },
  };
}

export function buildExternalDropState(params: {
  ev: DragEvent;
  activeKind: ExternalDragKind | null;
  trackId: string | null;
  belowLast: boolean;
  hoverClipId: string | null;
  canCreateTrack: boolean;
  lockedTrackIds: Set<string>;
  rawUs: number;
  snapWithGuide: (rawUs: number, bypass: boolean) => { us: number; guideUs: number | null };
}): { kind: ExternalDragKind; preview: ExternalDropPreview } | null {
  const { ev, activeKind, trackId, belowLast, hoverClipId, canCreateTrack, lockedTrackIds, rawUs, snapWithGuide } = params;
  const kind = detectExternalDragKind(ev.dataTransfer) ?? activeKind;
  if (!kind || (belowLast && (!canCreateTrack || !canExternalDragCreateTrack(kind)))) return null;
  ev.preventDefault();
  const locked = trackId ? lockedTrackIds.has(trackId) : false;
  if (ev.dataTransfer) ev.dataTransfer.dropEffect = locked && kind === 'effect' ? 'none' : 'copy';
  const meta = defaultExternalDropLabel(kind);
  const snap = snapWithGuide(rawUs, ev.ctrlKey);
  return {
    kind,
    preview: { kind, trackId, belowLast, startUs: snap.us, durationUs: meta.durationUs, label: meta.label, hoverClipId, trackLocked: locked, snapGuideUs: kind === 'effect' ? null : snap.guideUs },
  };
}

export function zoomStripAtClientX(params: {
  factor: number;
  clientX: number;
  pxPerSec: number;
  wrap: HTMLElement | null;
  headW: number;
  setPx: (next: number) => void;
  onSync: () => void;
}): void {
  const { factor, clientX, pxPerSec, wrap, headW, setPx, onSync } = params;
  const next = Math.max(TIMELINE_MIN_PX_PER_SEC, Math.min(TIMELINE_MAX_PX_PER_SEC, pxPerSec * factor));
  if (!wrap || next === pxPerSec) { setPx(next); return; }
  const wrapRect = wrap.getBoundingClientRect();
  const lanesVp = Math.max(1, wrap.clientWidth - headW);
  const pointerX = Math.max(0, Math.min(lanesVp, clientX - (wrapRect.left + headW)));
  const anchorSec = (wrap.scrollLeft + pointerX) / pxPerSec;
  flushSync(() => setPx(next));
  wrap.scrollLeft = Math.max(0, anchorSec * next - pointerX);
  onSync();
}

export function handleStripWheelEvent(params: {
  event: WheelEvent;
  wrap: HTMLElement | null;
  pxPerSec: number;
  headW: number;
  setPx: (next: number) => void;
  onSync: () => void;
}): void {
  const { event, wrap, pxPerSec, headW, setPx, onSync } = params;
  if (!wrap) return;
  if (isZoomWheelGesture(event)) {
    event.preventDefault();
    const factor = computeWheelZoomFactor(event);
    if (factor !== 1) zoomStripAtClientX({ factor, clientX: event.clientX, pxPerSec, wrap, headW, setPx, onSync });
  } else if (
    event.altKey ||
    (wrap.scrollHeight <= wrap.clientHeight && Math.abs(event.deltaY) > Math.abs(event.deltaX))
  ) {
    event.preventDefault();
    wrap.scrollLeft = Math.max(0, wrap.scrollLeft + normalizeWheelDelta(event));
    onSync();
  }
}

export function computeWorkHandlePatch(params: {
  handle: 'in' | 'out';
  rawUs: number;
  fps: number;
  workArea: { inUs: number | null; outUs: number | null; trackIds: string[] | null };
  alignUs: (us: number) => number;
}): { inUs: number | null; outUs: number | null; trackIds: string[] | null } {
  const { handle, rawUs, fps, workArea, alignUs } = params;
  const fUs = Math.max(1, Math.round(1_000_000 / Math.max(1, fps)));
  if (handle === 'in') {
    const maxIn = workArea.outUs !== null ? Math.max(0, workArea.outUs - fUs) : rawUs;
    return { ...workArea, inUs: alignUs(Math.min(rawUs, maxIn)) };
  }
  const minOut = workArea.inUs !== null ? workArea.inUs + fUs : fUs;
  return { ...workArea, outUs: alignUs(Math.max(rawUs, minOut)) };
}

export function computeClipDragPill(
  clipDrag: ClipDragState,
  tracksScrollEl: HTMLElement | null,
  formatDelta: (us: number) => string,
): { left: number; top: number; text: string } {
  const deltaUs = clipDrag.mode === 'trim-right' ? clipDrag.previewDurationUs - clipDrag.origDurationUs : clipDrag.deltaUs;
  const top = Math.max((tracksScrollEl?.getBoundingClientRect().top ?? 0) + 4, clipDrag.pointerY - 26);
  const maxW = typeof window !== 'undefined' ? window.innerWidth : 1280;
  const left = Math.min(maxW - 190, Math.max(8, clipDrag.pointerX + 14));
  const text = clipDrag.targetTrackLocked
    ? 'Piste verrouillée'
    : clipDrag.insertTrackAtIndex !== null
      ? `+ Nouvelle piste · Δ ${formatDelta(deltaUs)}s`
      : clipDrag.willAutoStack
        ? `Empilement auto · Δ ${formatDelta(deltaUs)}s`
        : `Δ ${formatDelta(deltaUs)}s${clipDrag.movingClipIds.length > 1 ? ` · ${clipDrag.movingClipIds.length} clips` : ''}`;
  return { left, top, text };
}

export function stepAutoScrollContainer(
  tracksScrollEl: HTMLElement | null,
  dx: number,
  dy: number,
  onHorizontalSync: () => void,
): boolean {
  if (!tracksScrollEl) return false;
  let scrolled = false;
  if (dx !== 0) {
    const prev = tracksScrollEl.scrollLeft;
    tracksScrollEl.scrollLeft = Math.max(0, prev + dx);
    if (tracksScrollEl.scrollLeft !== prev) { onHorizontalSync(); scrolled = true; }
  }
  if (dy !== 0) {
    const prev = tracksScrollEl.scrollTop;
    const maxTop = Math.max(0, tracksScrollEl.scrollHeight - tracksScrollEl.clientHeight);
    tracksScrollEl.scrollTop = Math.max(0, Math.min(maxTop, prev + dy));
    if (tracksScrollEl.scrollTop !== prev) scrolled = true;
  }
  return scrolled;
}

export function computeHiddenTrackIds(params: {
  foldedIds: Set<string>;
  motionMode: boolean;
  hideShyTracks: boolean;
  shyTrackIds: string[];
  isolationTrackIds: string[] | null;
  tracks: Array<{ track_id: string; name?: string; locked?: boolean }>;
}): Set<string> {
  const m = new Set(params.foldedIds);
  if (params.motionMode && params.hideShyTracks) {
    for (const id of params.shyTrackIds) m.add(id);
  }
  if (params.motionMode && params.isolationTrackIds) {
    const ok = new Set(params.isolationTrackIds);
    for (const tr of params.tracks) if (!ok.has(tr.track_id)) m.add(tr.track_id);
  }
  // Hide empty default ghost tracks ("Piste 1..4", duplicate empty "Voix off")
  // only when at least one track is populated and no drag is currently targeting tracks.
  const comp = studio.activeComp;
  if (comp && !studio.timelineDragActive && params.tracks.length > 1) {
    const populated = new Set<string>();
    for (const c of comp.video_clips ?? []) populated.add(c.track_id);
    for (const c of comp.image_clips ?? []) populated.add(c.track_id);
    for (const c of comp.audio_clips ?? []) populated.add(c.track_id);
    for (const c of comp.text_clips ?? []) populated.add(c.track_id);
    for (const c of comp.graphic_clips ?? []) populated.add(c.track_id);
    for (const c of comp.quiz_clips ?? []) populated.add(c.track_id);
    if (populated.size > 0) {
      const hasPopulatedVoiceTrack = params.tracks.some(
        (tr) => populated.has(tr.track_id) && (tr.name ?? '').toLowerCase().includes('voix'),
      );
      for (const tr of params.tracks) {
        if (tr.locked || populated.has(tr.track_id)) continue;
        const norm = (tr.name ?? '').trim().toLowerCase();
        const isDefaultEmpty = /^piste\s*[1-4]$/.test(norm);
        const isDuplicateEmptyVoice = norm === 'voix off' && hasPopulatedVoiceTrack;
        if (isDefaultEmpty || isDuplicateEmptyVoice) {
          m.add(tr.track_id);
        }
      }
    }
  }
  return m;
}

export function applyUnmovedClipClick(
  d: ClipDragState,
  selectedClipIds: string[],
  selectClip: (id: string, additive: boolean, isolate?: boolean) => void,
): void {
  if (d.mode !== 'move') return;
  if (d.ctrlKey || d.shiftKey) selectClip(d.clipId, true, d.altKey);
  else if (d.altKey) selectClip(d.clipId, false, true);
  else if (d.wasAlreadySelected && selectedClipIds.length > 1) selectClip(d.clipId, false, false);
  else if (!selectedClipIds.includes(d.clipId)) selectClip(d.clipId, false, false);
}

export function computeFitZoomPx(
  tracksScrollEl: HTMLElement | null,
  headW: number,
  durationUs: number,
): number {
  const vw = Math.max(240, (tracksScrollEl?.clientWidth ?? 900) - headW);
  const durSec = Math.max(8, durationUs / 1_000_000 + 2);
  return Math.max(TIMELINE_MIN_PX_PER_SEC, Math.min(TIMELINE_MAX_PX_PER_SEC, (vw - 24) / durSec));
}

export function zoomStripAtPlayhead(params: {
  factor: number;
  pxPerSec: number;
  playheadUs: number;
  tracksScrollEl: HTMLElement | null;
  setPx: (next: number) => void;
  onSync: () => void;
}): void {
  const { factor, pxPerSec, playheadUs, tracksScrollEl, setPx, onSync } = params;
  const next = Math.max(TIMELINE_MIN_PX_PER_SEC, Math.min(TIMELINE_MAX_PX_PER_SEC, pxPerSec * factor));
  if (!tracksScrollEl || next === pxPerSec) { setPx(next); return; }
  const vx = (playheadUs / 1_000_000) * pxPerSec - tracksScrollEl.scrollLeft;
  setPx(next);
  requestAnimationFrame(() => {
    tracksScrollEl.scrollLeft = Math.max(0, (playheadUs / 1_000_000) * next - vx);
    onSync();
  });
}

/** Zone de travail calée sur le clip sélectionné, ou sur celui sous la tête de lecture. */
export function workAreaForCurrentClip(
  view: { selectedClip: UnifiedClipRef | null; allClips: UnifiedClipRef[]; playheadUs: number },
  alignUs: (us: number) => number,
): { inUs: number; outUs: number } | null {
  const at = view.playheadUs;
  const clip =
    view.selectedClip ?? view.allClips.find((c) => at >= c.startUs && at < c.startUs + c.durationUs) ?? null;
  if (!clip) return null;
  const inUs = alignUs(clip.startUs);
  const outUs = alignUs(clip.startUs + clip.durationUs);
  return outUs > inUs ? { inUs, outUs } : null;
}

export function computeTimelineDropFlags(params: {
  comp: ExtendedComposition | null;
  shareSelectionEnabled: boolean;
  clipDrag: ClipDragState | null;
  activeExtKind: ExternalDragKind | null;
  externalDrop: ExternalDropPreview | null;
  maxTracks: number;
}): { canCreateTrack: boolean; createTrackDropActive: boolean; createTrackDropArmed: boolean } {
  const { comp, shareSelectionEnabled, clipDrag, activeExtKind, externalDrop, maxTracks } = params;
  const canCreateTrack = Boolean(comp) && (comp?.tracks.length ?? 0) < maxTracks && !shareSelectionEnabled;
  const createTrackDropActive =
    canCreateTrack && ((clipDrag?.mode === 'move' && clipDrag.moved) || canExternalDragCreateTrack(activeExtKind));
  const createTrackDropArmed =
    createTrackDropActive &&
    ((clipDrag?.mode === 'move' &&
      clipDrag.moved &&
      clipDrag.insertTrackAtIndex !== null &&
      clipDrag.insertTrackAtIndex >= (comp?.tracks.length ?? 0)) ||
      (externalDrop?.belowLast ?? false));
  return { canCreateTrack, createTrackDropActive, createTrackDropArmed };
}

export function observeStripLayout(
  sectionEl: HTMLElement | null,
  getHeadW: () => number,
  onLayout: (laneHeadersWidth: number, lanesViewportW: number) => void,
): (() => void) | undefined {
  if (!sectionEl) return undefined;
  const ro = new ResizeObserver((es) => {
    const w = es[0]?.contentRect.width ?? 0;
    onLayout(w >= 1180 ? 220 : 172, Math.max(240, w - getHeadW()));
  });
  ro.observe(sectionEl);
  return () => ro.disconnect();
}

export function bindOverviewBarHandlers(
  getScrollEl: () => HTMLElement | null,
  setPx: (px: number) => void,
  syncHScroll: () => void,
) {
  return {
    onSetScrollLeft: (px: number) => {
      const el = getScrollEl();
      if (el) { el.scrollLeft = Math.max(0, px); syncHScroll(); }
    },
    onZoomWindow: (nextPx: number, nextScroll: number) => {
      setPx(nextPx);
      window.requestAnimationFrame(() => {
        const el = getScrollEl();
        if (el) { el.scrollLeft = Math.max(0, nextScroll); syncHScroll(); }
      });
    },
  };
}

export function stepWorkTranslateDrag(
  drag: { startClientX: number; origInUs: number; origOutUs: number; previewInUs: number; previewOutUs: number },
  clientX: number,
  pxPerSec: number,
  durationUs: number,
  snappedInUs: number,
) {
  const span = drag.origOutUs - drag.origInUs;
  const rawDelta = ((clientX - drag.startClientX) / Math.max(0.5, pxPerSec)) * 1_000_000;
  const inUs = Math.max(0, Math.min(snappedInUs, Math.max(0, durationUs - span)));
  void rawDelta;
  return { ...drag, previewInUs: inUs, previewOutUs: inUs + span };
}

export function computeWorkAreaEdgePatch(
  edge: 'in' | 'out',
  playheadUs: number,
  workArea: { inUs: number | null; outUs: number | null; trackIds: string[] | null },
  alignUs: (us: number) => number,
) {
  const pt = alignUs(playheadUs);
  if (edge === 'in') {
    return { inUs: pt, outUs: workArea.outUs !== null && workArea.outUs > pt ? workArea.outUs : null, trackIds: workArea.trackIds };
  }
  return { inUs: workArea.inUs !== null && workArea.inUs < pt ? workArea.inUs : null, outUs: pt, trackIds: workArea.trackIds };
}

export function computeRulerHoverInfo(
  ev: PointerEvent,
  sectionEl: HTMLElement | null,
  clipDrag: ClipDragState | null,
  clientXToUs: (x: number, el: HTMLElement) => number,
): { us: number; x: number; top: number; height: number } | null {
  if (clipDrag) return null;
  const el = ev.currentTarget as HTMLElement;
  const r = el.getBoundingClientRect();
  return { us: clientXToUs(ev.clientX, el), x: ev.clientX, top: r.top, height: Math.max(0, (sectionEl?.getBoundingClientRect().bottom ?? r.bottom) - r.top - 4) };
}

export async function toggleStripLinkButton(
  host: { linkPendingClipId: string | null; selectedClipId: string | null; linkedSelected: boolean; toggleLinkSelection: () => Promise<void> },
  notify: (kind: 'info', msg: string) => void,
): Promise<void> {
  if (host.linkPendingClipId) { host.linkPendingClipId = null; notify('info', 'Liaison annulée.'); return; }
  if (!host.selectedClipId) return;
  if (host.linkedSelected) { await host.toggleLinkSelection(); return; }
  host.linkPendingClipId = host.selectedClipId;
  notify('info', 'Choisis le second clip à lier.');
}

export function executeStripLaneDrop(
  ev: DragEvent,
  trackId: string,
  dropUs: number,
  host: typeof studio,
  handleLaneDrop: (ev: DragEvent, dropUs: number, trackId: string, actions: typeof studio) => void,
): void {
  ev.preventDefault();
  if (ev.dataTransfer?.files?.length) {
    void host.importDroppedFiles(ev.dataTransfer.files, { startUs: dropUs, trackId, insertOnTimeline: true });
    return;
  }
  handleLaneDrop(ev, dropUs, trackId, host);
}

export function autoScrollTracksOnDragOver(
  e: DragEvent,
  active: boolean,
  scrollEl: HTMLElement | null,
): void {
  if (!active || !scrollEl) return;
  const r = scrollEl.getBoundingClientRect();
  if (e.clientY >= r.bottom - 30) scrollEl.scrollTop += 14;
  else if (e.clientY <= r.top + 30) scrollEl.scrollTop = Math.max(0, scrollEl.scrollTop - 14);
}

export function resolveStripHoverAxisUs(
  ev: PointerEvent,
  lanesInnerEl: HTMLElement | null,
  enabled: boolean,
  clientXToUs: (x: number, el: HTMLElement) => number,
  snap: (raw: number, bypass: boolean) => number,
): number | null {
  if (!lanesInnerEl || !enabled) return null;
  return snap(clientXToUs(ev.clientX, lanesInnerEl), ev.ctrlKey);
}

/** Défilement qui place la tête de lecture au milieu de la zone visible. */
export function centeredScrollLeft(playheadUs: number, pxPerSec: number, clientWidth: number, headW: number): number {
  return Math.max(0, (playheadUs / 1_000_000) * pxPerSec - Math.max(200, clientWidth - headW) / 2);
}
