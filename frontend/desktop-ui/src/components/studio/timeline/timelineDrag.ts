import type { UnifiedClipRef } from '../../../lib/studio.svelte';
import { alignToFrame } from './timelineHelpers';
import { studioX5 } from '../../../lib/studio/studioX5.svelte';
import {
  beginCanvasPointerDrag,
  cancelCanvasPointerDrag,
  createDragEntity,
  finishCanvasPointerDrag,
  hasActiveCanvasPointerDrag,
  updateCanvasPointerDrag,
} from '../../../lib/dragEntity';

export interface ClipDragOrigin {
  clipId: string;
  startUs: number;
  durationUs: number;
  sourceInUs: number;
  hasSourceIn: boolean;
  trackId: string;
}

export interface ClipDragState {
  clipId: string;
  movingClipIds: string[];
  origins: Record<string, ClipDragOrigin>;
  mode: 'move' | 'trim-left' | 'trim-right';
  origStartUs: number;
  origDurationUs: number;
  origSourceInUs: number;
  hasSourceIn: boolean;
  origTrackId: string;
  previewTrackId: string;
  createTrackOnDrop: boolean;
  movingIsAudio: boolean;
  insertTrackAtIndex: number | null;
  willAutoStack: boolean;
  targetTrackIncompatible: boolean;
  startClientX: number;
  startClientY: number;
  startScrollLeft: number;
  deltaUs: number;
  previewStartUs: number;
  previewDurationUs: number;
  previewSourceInUs: number;
  moved: boolean;
  pointerX: number;
  pointerY: number;
  collision: boolean;
  targetTrackLocked: boolean;
  snapGuideUs: number | null;
  pointerId: number;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  wasAlreadySelected: boolean;
}

export type ExternalDragKind = 'media' | 'text' | 'template' | 'brick' | 'effect' | 'os-files';

export interface ExternalDropPreview {
  kind: ExternalDragKind;
  trackId: string | null;
  belowLast: boolean;
  startUs: number;
  durationUs: number;
  label: string;
  hoverClipId: string | null;
  trackLocked: boolean;
  snapGuideUs: number | null;
}

export function expandMovingClipIds(
  anchorClipId: string,
  selectedClipIds: string[],
  linkedGroups: string[][],
): string[] {
  const seed = selectedClipIds.includes(anchorClipId)
    ? [...selectedClipIds]
    : [anchorClipId];
  const set = new Set<string>(seed);
  let expanded = true;
  while (expanded) {
    expanded = false;
    for (const group of linkedGroups) {
      if (group.some((id) => set.has(id))) {
        for (const id of group) {
          if (!set.has(id)) {
            set.add(id);
            expanded = true;
          }
        }
      }
    }
  }
  return [...set];
}

export function buildDragOrigins(
  clipIds: string[],
  allClips: UnifiedClipRef[],
): Record<string, ClipDragOrigin> {
  const out: Record<string, ClipDragOrigin> = {};
  for (const id of clipIds) {
    const clip = allClips.find((item) => item.clipId === id);
    if (!clip) continue;
    out[id] = {
      clipId: clip.clipId,
      startUs: clip.startUs,
      durationUs: clip.durationUs,
      sourceInUs: clip.sourceInUs ?? 0,
      hasSourceIn: clip.sourceInUs !== undefined,
      trackId: clip.trackId,
    };
  }
  return out;
}

export function minStartUsInOrigins(origins: Record<string, ClipDragOrigin>): number {
  let min = Number.POSITIVE_INFINITY;
  for (const item of Object.values(origins)) {
    if (item.startUs < min) min = item.startUs;
  }
  return Number.isFinite(min) ? min : 0;
}

export function computeSnapWithGuide(
  rawUs: number,
  fps: number,
  autoSnap: boolean,
  bypassSnap: boolean,
  pxPerSec: number,
  playheadUs: number,
  markers: Array<{ time_us: number }>,
  allClips: Array<{ clipId: string; startUs: number; durationUs: number }>,
  ignoreClipIds?: Set<string>,
): { us: number; snapped: boolean; guideUs: number | null } {
  const target = alignToFrame(Math.max(0, rawUs), fps);
  if (!autoSnap || bypassSnap) {
    return { us: target, snapped: false, guideUs: null };
  }
  const thresholdUs = (8 / Math.max(1, pxPerSec)) * 1_000_000;
  let nearest = target;
  let nearestDistance = thresholdUs + 1;
  let snapped = false;
  const consider = (candidate: number) => {
    const distance = Math.abs(candidate - target);
    if (distance < nearestDistance) {
      nearest = candidate;
      nearestDistance = distance;
      snapped = true;
    }
  };
  consider(0);
  consider(playheadUs);
  for (const marker of markers) consider(marker.time_us);
  for (const clip of allClips) {
    if (ignoreClipIds?.has(clip.clipId)) continue;
    consider(clip.startUs);
    consider(clip.startUs + clip.durationUs);
  }
  const aligned = alignToFrame(nearest, fps);
  return { us: aligned, snapped, guideUs: snapped ? aligned : null };
}

export function hasMultiClipCollision(
  drag: ClipDragState,
  allClips: Array<{ clipId: string; trackId: string; startUs: number; durationUs: number }>,
): boolean {
  if (drag.createTrackOnDrop) return false;
  const ignore = new Set(drag.movingClipIds);
  for (const id of drag.movingClipIds) {
    const origin = drag.origins[id];
    if (!origin) continue;
    const targetTrackId =
      drag.mode === 'move' && origin.trackId === drag.origTrackId
        ? drag.previewTrackId
        : origin.trackId;
    const startUs =
      drag.mode === 'move'
        ? Math.max(0, origin.startUs + drag.deltaUs)
        : id === drag.clipId
          ? drag.previewStartUs
          : origin.startUs;
    const durationUs =
      id === drag.clipId && drag.mode !== 'move'
        ? drag.previewDurationUs
        : origin.durationUs;
    const endUs = startUs + durationUs;
    const hit = allClips.some(
      (c) =>
        !ignore.has(c.clipId) &&
        c.trackId === targetTrackId &&
        c.startUs < endUs &&
        c.startUs + c.durationUs > startUs,
    );
    if (hit) return true;
  }
  return false;
}

export type TrackFamily = 'empty' | 'audio' | 'visual' | 'mixed';

export function getTrackFamily(
  trackId: string,
  allClips: UnifiedClipRef[],
  ignoreClipIds?: Set<string>,
): TrackFamily {
  let hasAudio = false;
  let hasVisual = false;
  for (const c of allClips) {
    if (c.trackId !== trackId || ignoreClipIds?.has(c.clipId)) continue;
    if (c.kind === 'audio') hasAudio = true;
    else hasVisual = true;
  }
  if (!hasAudio && !hasVisual) return 'empty';
  if (hasAudio && !hasVisual) return 'audio';
  if (!hasAudio && hasVisual) return 'visual';
  return 'mixed';
}

export function isTrackFamilyCompatible(family: TrackFamily, movingIsAudio: boolean): boolean {
  if (family === 'empty' || family === 'mixed') return true;
  return movingIsAudio ? family === 'audio' : family === 'visual';
}

export function findLaneHitWithLock(
  lanesInnerEl: HTMLElement | null,
  clientY: number,
  lockedTrackIds: Set<string>,
  tracksScrollEl: HTMLElement | null = null,
  totalTracksCount?: number,
): {
  trackId: string | null;
  belowLast: boolean;
  aboveFirst: boolean;
  insertTrackAtIndex: number | null;
  trackLocked: boolean;
} {
  if (!lanesInnerEl) {
    return {
      trackId: null,
      belowLast: false,
      aboveFirst: false,
      insertTrackAtIndex: null,
      trackLocked: false,
    };
  }
  const lanes = Array.from(lanesInnerEl.querySelectorAll<HTMLElement>('.tl-lane[data-track-id]'));
  if (lanes.length === 0) {
    return {
      trackId: null,
      belowLast: false,
      aboveFirst: false,
      insertTrackAtIndex: null,
      trackLocked: false,
    };
  }

  const firstRect = lanes[0].getBoundingClientRect();
  const scrollTop = tracksScrollEl?.scrollTop ?? 0;
  const scrollRect = tracksScrollEl?.getBoundingClientRect();
  const maxScrollTop = tracksScrollEl
    ? Math.max(0, tracksScrollEl.scrollHeight - tracksScrollEl.clientHeight)
    : 0;

  if (scrollRect && clientY < scrollRect.top) {
    if (scrollTop <= 2) {
      return {
        trackId: null,
        belowLast: false,
        aboveFirst: true,
        insertTrackAtIndex: 0,
        trackLocked: false,
      };
    }
    const visibleFirst =
      lanes.find((lane) => lane.getBoundingClientRect().bottom > scrollRect.top + 4) ?? lanes[0];
    const trackId = visibleFirst.dataset.trackId ?? null;
    return {
      trackId,
      belowLast: false,
      aboveFirst: false,
      insertTrackAtIndex: null,
      trackLocked: trackId ? lockedTrackIds.has(trackId) : false,
    };
  }

  if (scrollRect && clientY > scrollRect.bottom && scrollTop < maxScrollTop - 2) {
    let visibleLast = lanes[lanes.length - 1];
    for (let i = lanes.length - 1; i >= 0; i -= 1) {
      if (lanes[i].getBoundingClientRect().top < scrollRect.bottom - 4) {
        visibleLast = lanes[i];
        break;
      }
    }
    const trackId = visibleLast.dataset.trackId ?? null;
    return {
      trackId,
      belowLast: false,
      aboveFirst: false,
      insertTrackAtIndex: null,
      trackLocked: trackId ? lockedTrackIds.has(trackId) : false,
    };
  }

  if (clientY <= firstRect.top + 4 && scrollTop <= 2) {
    return {
      trackId: null,
      belowLast: false,
      aboveFirst: true,
      insertTrackAtIndex: 0,
      trackLocked: false,
    };
  }

  let lastBottom = firstRect.bottom;
  for (let i = 0; i < lanes.length; i += 1) {
    const lane = lanes[i];
    const rect = lane.getBoundingClientRect();
    lastBottom = Math.max(lastBottom, rect.bottom);
    if (clientY >= rect.top && clientY <= rect.bottom) {
      const realIndexAttr = lane.dataset.trackIndex;
      const realIndex = realIndexAttr !== undefined ? Number(realIndexAttr) : i;
      if (i > 0 && clientY - rect.top <= 5 && Number.isFinite(realIndex)) {
        return {
          trackId: null,
          belowLast: false,
          aboveFirst: false,
          insertTrackAtIndex: realIndex,
          trackLocked: false,
        };
      }
      const trackId = lane.dataset.trackId ?? null;
      return {
        trackId,
        belowLast: false,
        aboveFirst: false,
        insertTrackAtIndex: null,
        trackLocked: trackId ? lockedTrackIds.has(trackId) : false,
      };
    }
  }

  if (clientY > lastBottom) {
    const count = totalTracksCount ?? lanes.length;
    return {
      trackId: null,
      belowLast: true,
      aboveFirst: false,
      insertTrackAtIndex: count,
      trackLocked: false,
    };
  }

  return {
    trackId: null,
    belowLast: false,
    aboveFirst: false,
    insertTrackAtIndex: null,
    trackLocked: false,
  };
}

export function computeAutoScrollDelta(
  clientX: number,
  clientY: number,
  tracksScrollEl: HTMLElement | null,
  laneHeadersWidth: number,
): { dx: number; dy: number } {
  if (!tracksScrollEl) return { dx: 0, dy: 0 };
  const r = tracksScrollEl.getBoundingClientRect();
  const edgePx = 36;
  const maxH = 18;
  const maxV = 12;

  let dx = 0;
  const lanesLeft = r.left + laneHeadersWidth;
  const lanesRight = r.right;
  if (clientX < lanesLeft + edgePx) {
    const ratio = Math.min(1.35, Math.max(0, (lanesLeft + edgePx - clientX) / edgePx));
    dx = -Math.ceil(ratio * maxH);
  } else if (clientX > lanesRight - edgePx) {
    const ratio = Math.min(1.35, Math.max(0, (clientX - (lanesRight - edgePx)) / edgePx));
    dx = Math.ceil(ratio * maxH);
  }

  let dy = 0;
  if (clientY < r.top + edgePx && tracksScrollEl.scrollTop > 0) {
    const clampedY = Math.max(r.top - 120, clientY);
    const ratio = Math.min(1.35, Math.max(0, (r.top + edgePx - clampedY) / edgePx));
    dy = -Math.ceil(ratio * maxV);
  } else if (
    clientY > r.bottom - edgePx &&
    tracksScrollEl.scrollTop < tracksScrollEl.scrollHeight - tracksScrollEl.clientHeight
  ) {
    const clampedY = Math.min(r.bottom + 80, clientY);
    const ratio = Math.min(1.35, Math.max(0, (clampedY - (r.bottom - edgePx)) / edgePx));
    dy = Math.ceil(ratio * maxV);
  }
  return { dx, dy };
}

export function detectExternalDragKind(dataTransfer: DataTransfer | null): ExternalDragKind | null {
  if (!dataTransfer) return null;
  const types = Array.from(dataTransfer.types ?? []);
  if (types.includes('application/x-tc-effect')) return 'effect';
  if (types.includes('application/x-tc-transition')) return 'effect';
  if (types.includes('application/x-tc-grade')) return 'effect';
  if (types.includes('application/x-tc-text-preset')) return 'text';
  if (types.includes('application/x-tc-template')) return 'template';
  if (types.includes('application/x-tc-brick')) return 'brick';
  if (types.includes('application/x-tc-media')) return 'media';
  if (types.includes('Files')) return 'os-files';
  return null;
}

export function canExternalDragCreateTrack(kind: ExternalDragKind | null): boolean {
  return kind !== null && kind !== 'effect';
}

export function defaultExternalDropLabel(kind: ExternalDragKind): { label: string; durationUs: number } {
  switch (kind) {
    case 'effect':
      return { label: 'Effet vidéo', durationUs: 0 };
    case 'text':
      return { label: 'Nouveau texte', durationUs: 3_000_000 };
    case 'template':
      return { label: 'Gabarit motion', durationUs: 6_000_000 };
    case 'brick':
      return { label: 'Brique gabarit', durationUs: 4_000_000 };
    case 'os-files':
      return { label: 'Importer fichier(s)', durationUs: 4_000_000 };
    case 'media':
    default:
      return { label: 'Média', durationUs: 4_000_000 };
  }
}

export function updateClipDragOnMove(
  current: ClipDragState,
  pointer: { clientX: number; clientY: number; ctrlKey: boolean },
  ctx: {
    pxPerSec: number;
    lanesWrapEl: HTMLElement | null;
    lanesInnerEl: HTMLElement | null;
    tracksScrollEl?: HTMLElement | null;
    canCreateTrack?: boolean;
    totalTracksCount?: number;
    lockedTrackIds: Set<string>;
    allClips: UnifiedClipRef[];
    snapWithGuide: (rawUs: number, bypassSnap: boolean, ignoreIds?: Set<string>) => { us: number; snapped: boolean; guideUs: number | null };
    sourceLimitUs: (clipId: string) => number | null;
  },
): { next: ClipDragState; becameMoved: boolean } {
  const scrollDeltaX = (ctx.lanesWrapEl?.scrollLeft ?? 0) - current.startScrollLeft;
  const dx = pointer.clientX - current.startClientX + scrollDeltaX;
  const dy = pointer.clientY - current.startClientY;
  let moved = current.moved;
  let becameMoved = false;
  if (!moved && (Math.abs(dx) > 3 || (current.mode === 'move' && Math.abs(dy) > 3))) {
    moved = true;
    becameMoved = true;
  }
  if (!moved) return { next: current, becameMoved: false };

  const deltaUsRaw = (dx / ctx.pxPerSec) * 1_000_000;
  const ignoreIds = new Set(current.movingClipIds);
  const bypassSnap = pointer.ctrlKey;

  if (current.mode === 'move') {
    // Pont pointeur sortant Timeline <canvas> -> Chat (0 octet ajouté à StudioTimelineStrip.svelte)
    if (!hasActiveCanvasPointerDrag()) {
      const anchor = ctx.allClips.find((c) => c.clipId === current.clipId);
      if (anchor) {
        beginCanvasPointerDrag(
          createDragEntity({
            kind: 'clip',
            id: anchor.clipId,
            label: anchor.label,
            detail: `${anchor.kind} · ${(anchor.startUs / 1_000_000).toFixed(1)}s`,
            startUs: anchor.startUs,
            endUs: anchor.startUs + anchor.durationUs,
          }),
          pointer.clientX,
          pointer.clientY,
        );
      }
    }
    const overChat = updateCanvasPointerDrag(pointer.clientX, pointer.clientY);

    const lane = findLaneHitWithLock(
      ctx.lanesInnerEl,
      pointer.clientY,
      ctx.lockedTrackIds,
      ctx.tracksScrollEl ?? null,
      ctx.totalTracksCount,
    );
    const minStart = minStartUsInOrigins(current.origins);
    const snapStart = ctx.snapWithGuide(current.origStartUs + deltaUsRaw, bypassSnap, ignoreIds);
    let deltaUs = snapStart.us - current.origStartUs;
    let snapGuideUs = snapStart.guideUs;
    if (!snapStart.snapped) {
      const snapEnd = ctx.snapWithGuide(
        current.origStartUs + current.origDurationUs + deltaUsRaw,
        bypassSnap,
        ignoreIds,
      );
      if (snapEnd.snapped) {
        deltaUs = snapEnd.us - (current.origStartUs + current.origDurationUs);
        snapGuideUs = snapEnd.guideUs;
      }
    }
    deltaUs = Math.max(-minStart, deltaUs);
    const previewStartUs = Math.max(0, current.origStartUs + deltaUs);
    const canCreate = ctx.canCreateTrack ?? true;

    let insertTrackAtIndex: number | null = null;
    let createTrackOnDrop = false;
    let nextTrackId = current.previewTrackId;
    let willAutoStack = false;
    let targetTrackIncompatible = false;
    let collision = false;

    if (lane.insertTrackAtIndex !== null && canCreate) {
      insertTrackAtIndex = lane.insertTrackAtIndex;
      createTrackOnDrop = true;
    } else if (lane.trackId) {
      if (!lane.trackLocked) {
        nextTrackId = lane.trackId;
      }
      const candidateNext: ClipDragState = {
        ...current,
        moved,
        pointerX: pointer.clientX,
        pointerY: pointer.clientY,
        deltaUs,
        previewStartUs,
        previewTrackId: lane.trackId,
        createTrackOnDrop: false,
        insertTrackAtIndex: null,
        targetTrackLocked: lane.trackLocked,
        snapGuideUs,
      };
      if (lane.trackLocked) {
        collision = true;
      } else {
        const family = getTrackFamily(lane.trackId, ctx.allClips, ignoreIds);
        const incompatible = !isTrackFamilyCompatible(family, current.movingIsAudio);
        const hasOverlap = hasMultiClipCollision(candidateNext, ctx.allClips);
        if (incompatible || hasOverlap) {
          willAutoStack = true;
          targetTrackIncompatible = incompatible;
        }
      }
    }

    const next: ClipDragState = {
      ...current,
      moved,
      pointerX: pointer.clientX,
      pointerY: pointer.clientY,
      deltaUs,
      previewStartUs,
      previewTrackId: nextTrackId,
      createTrackOnDrop: overChat ? false : createTrackOnDrop,
      insertTrackAtIndex: overChat ? null : insertTrackAtIndex,
      willAutoStack: overChat ? false : willAutoStack,
      targetTrackIncompatible: overChat ? false : targetTrackIncompatible,
      targetTrackLocked: overChat ? false : lane.trackLocked,
      snapGuideUs: overChat ? null : snapGuideUs,
      collision: overChat ? false : collision,
    };
    return { next, becameMoved };
  }

  if (current.mode === 'trim-left') {
    const snap = ctx.snapWithGuide(current.origStartUs + deltaUsRaw, bypassSnap, ignoreIds);
    let startUs = snap.us;
    let trimmed = startUs - current.origStartUs;
    let sourceInUs = current.origSourceInUs;
    let durationUs = current.origDurationUs - trimmed;
    if (current.hasSourceIn) {
      sourceInUs = current.origSourceInUs + trimmed;
      if (sourceInUs < 0) {
        trimmed -= sourceInUs;
        sourceInUs = 0;
        startUs = current.origStartUs + trimmed;
        durationUs = current.origDurationUs - trimmed;
      }
      const limit = ctx.sourceLimitUs(current.clipId);
      if (limit !== null) durationUs = Math.min(durationUs, limit - sourceInUs);
    }
    if (durationUs < 100_000) {
      durationUs = 100_000;
      startUs = current.origStartUs + current.origDurationUs - 100_000;
      sourceInUs = current.hasSourceIn
        ? current.origSourceInUs + (startUs - current.origStartUs)
        : current.origSourceInUs;
    }
    const next: ClipDragState = {
      ...current,
      moved,
      pointerX: pointer.clientX,
      pointerY: pointer.clientY,
      deltaUs: startUs - current.origStartUs,
      previewStartUs: startUs,
      previewDurationUs: durationUs,
      previewSourceInUs: sourceInUs,
      snapGuideUs: snap.guideUs,
      collision: false,
    };
    next.collision = hasMultiClipCollision(next, ctx.allClips);
    return { next, becameMoved };
  }

  const snap = ctx.snapWithGuide(
    current.origStartUs + current.origDurationUs + deltaUsRaw,
    bypassSnap,
    ignoreIds,
  );
  let durationUs = Math.max(100_000, snap.us - current.origStartUs);
  const limit = ctx.sourceLimitUs(current.clipId);
  if (limit !== null) {
    durationUs = Math.min(durationUs, Math.max(100_000, limit - current.origSourceInUs));
  }
  const next: ClipDragState = {
    ...current,
    moved,
    pointerX: pointer.clientX,
    pointerY: pointer.clientY,
    deltaUs: durationUs - current.origDurationUs,
    previewDurationUs: durationUs,
    snapGuideUs: snap.guideUs,
    collision: false,
  };
  next.collision = hasMultiClipCollision(next, ctx.allClips);
  return { next, becameMoved };
}

/** Écrit le geste ; un push reçu pendant ce temps attend, il ne doit pas passer avant l'humain. */
export async function commitClipDragAction(
  d: ClipDragState,
  actions: {
    moveClips: (opts: {
      clipIds: string[];
      deltaUs: number;
      anchorClipId?: string;
      targetTrackId?: string;
      createTrackOnDrop?: boolean;
      insertTrackAtIndex?: number;
    }) => Promise<void>;
    moveOrTrimClip: (
      clipId: string,
      opts: { startUs?: number; durationUs?: number; trackId?: string; sourceInUs?: number },
    ) => Promise<void>;
  },
): Promise<void> {
  if (d.mode === 'move') {
    if (finishCanvasPointerDrag(d.pointerX, d.pointerY)) {
      return;
    }
    const trackChanged =
      d.insertTrackAtIndex !== null || d.createTrackOnDrop || d.previewTrackId !== d.origTrackId;
    const startChanged = d.deltaUs !== 0;
    if (!startChanged && !trackChanged) return;
    await actions.moveClips({
      clipIds: d.movingClipIds,
      deltaUs: d.deltaUs,
      anchorClipId: d.clipId,
      ...(d.insertTrackAtIndex !== null
        ? { insertTrackAtIndex: d.insertTrackAtIndex }
        : d.createTrackOnDrop
          ? { createTrackOnDrop: true }
          : d.previewTrackId !== d.origTrackId
            ? { targetTrackId: d.previewTrackId }
            : {}),
    });
  } else if (d.mode === 'trim-left') {
    cancelCanvasPointerDrag();
    if (
      d.previewStartUs === d.origStartUs &&
      d.previewDurationUs === d.origDurationUs &&
      (!d.hasSourceIn || d.previewSourceInUs === d.origSourceInUs)
    ) {
      return;
    }
    await actions.moveOrTrimClip(d.clipId, {
      startUs: d.previewStartUs,
      durationUs: d.previewDurationUs,
      ...(d.hasSourceIn ? { sourceInUs: d.previewSourceInUs } : {}),
    });
  } else if (d.previewDurationUs !== d.origDurationUs) {
    cancelCanvasPointerDrag();
    await actions.moveOrTrimClip(d.clipId, { durationUs: d.previewDurationUs });
  } else {
    cancelCanvasPointerDrag();
  }
}

export async function handleNewTrackDropAction(
  event: DragEvent,
  dropUs: number,
  actions: {
    applyTemplate: (templateId: string, opts?: { startUs?: number; transparentBackground?: boolean }) => Promise<void>;
    applyTemplateBrick: (templateId: string, trackName: string, startUs?: number, targetTrackId?: string, createTrackOnDrop?: boolean) => Promise<void>;
    addTextPreset: (preset: string, startUs?: number, trackId?: string, createTrackOnDrop?: boolean) => Promise<void>;
    insertMediaAsset: (opts: { assetId?: string; sourcePath?: string; kind?: string; startUs?: number; trackId?: string; createTrackOnDrop?: boolean }) => Promise<void>;
    importDroppedFiles: (files: FileList | File[], opts?: { startUs?: number; trackId?: string; createTrack?: boolean; insertOnTimeline?: boolean }) => Promise<void>;
  },
): Promise<void> {
  const dt = event.dataTransfer;
  if (!dt) return;
  if (dt.files && dt.files.length > 0) {
    await actions.importDroppedFiles(dt.files, { startUs: dropUs, createTrack: true, insertOnTimeline: true });
    return;
  }
  const rawTransition = dt.getData('application/x-tc-transition');
  if (rawTransition) {
    await studioX5.setTransition(rawTransition);
    return;
  }
  const rawGrade = dt.getData('application/x-tc-grade');
  if (rawGrade) {
    await studioX5.applyGrade({ lut_preset: rawGrade, intensity: 1 });
    return;
  }
  const rawTemplate = dt.getData('application/x-tc-template');
  if (rawTemplate) {
    try {
      const parsed = JSON.parse(rawTemplate) as { templateId: string; transparentBackground?: boolean };
      await actions.applyTemplate(parsed.templateId, {
        startUs: dropUs,
        transparentBackground: parsed.transparentBackground,
      });
    } catch {
      // ignore
    }
    return;
  }

  const rawBrick = dt.getData('application/x-tc-brick');
  if (rawBrick) {
    try {
      const parsed = JSON.parse(rawBrick) as { templateId: string; trackName: string };
      await actions.applyTemplateBrick(parsed.templateId, parsed.trackName, dropUs, undefined, true);
    } catch {
      // ignore
    }
    return;
  }
  const preset = dt.getData('application/x-tc-text-preset');
  if (preset) {
    await actions.addTextPreset(preset, dropUs, undefined, true);
    return;
  }
  const rawMedia = dt.getData('application/x-tc-media');
  if (rawMedia) {
    try {
      const parsed = JSON.parse(rawMedia) as { assetId?: string; sourcePath?: string; kind?: string };
      await actions.insertMediaAsset({ ...parsed, startUs: dropUs, createTrackOnDrop: true });
    } catch {
      // ignore
    }
  }
}
