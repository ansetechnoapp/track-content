export interface TimeWindowUs {
  startUs: number;
  endUs: number;
}

export function computeVisibleTimeWindowUs(
  scrollLeftPx: number,
  viewportWidthPx: number,
  pxPerSec: number,
  overscanPx = 420,
): TimeWindowUs {
  if (
    !Number.isFinite(viewportWidthPx) ||
    viewportWidthPx <= 0 ||
    !Number.isFinite(pxPerSec) ||
    pxPerSec <= 0
  ) {
    return { startUs: 0, endUs: Number.POSITIVE_INFINITY };
  }
  const safeScrollLeft = Number.isFinite(scrollLeftPx) ? Math.max(0, scrollLeftPx) : 0;
  const safeOverscan = Number.isFinite(overscanPx) ? Math.max(0, overscanPx) : 0;
  const startPx = Math.max(0, safeScrollLeft - safeOverscan);
  const endPx = safeScrollLeft + viewportWidthPx + safeOverscan;
  return {
    startUs: Math.floor((startPx / pxPerSec) * 1_000_000),
    endUs: Math.ceil((endPx / pxPerSec) * 1_000_000),
  };
}

export function buildPinnedClipIdSet(
  selectedClipIds: readonly string[],
  movingClipIds: readonly string[],
  hoverEffectClipId: string | null | undefined,
): Set<string> {
  const pinned = new Set<string>();
  for (const id of selectedClipIds) {
    if (id) pinned.add(id);
  }
  for (const id of movingClipIds) {
    if (id) pinned.add(id);
  }
  if (hoverEffectClipId) {
    pinned.add(hoverEffectClipId);
  }
  return pinned;
}

export function filterVisibleTrackClips<T extends { clipId: string }>(
  clips: readonly T[],
  windowUs: TimeWindowUs,
  getBounds: (clip: T) => { startUs: number; durationUs: number },
  pinnedIds: ReadonlySet<string>,
): T[] {
  if (windowUs.endUs === Number.POSITIVE_INFINITY) {
    return clips.slice();
  }
  return clips.filter((clip) => {
    if (pinnedIds.has(clip.clipId)) return true;
    const bounds = getBounds(clip);
    const clipEndUs = bounds.startUs + Math.max(1, bounds.durationUs);
    return clipEndUs >= windowUs.startUs && bounds.startUs <= windowUs.endUs;
  });
}
