import { flushSync } from 'svelte';
import { computeWheelZoomFactor, isZoomWheelGesture, normalizeWheelDelta } from '../../../lib/timelineWheel';
import { timelineViewport } from '../../../lib/studio/timelineViewport.svelte';
import { computeTimelineHeadWidth } from './timelineHelpers';

export function handleCanvasTimelineWheel(
  event: WheelEvent,
  scrollEl: HTMLElement | null,
  headWidth: number,
  onSync: () => void,
): void {
  if (!scrollEl) return;
  if (isZoomWheelGesture(event)) {
    event.preventDefault();
    const factor = computeWheelZoomFactor(event);
    if (factor === 1) return;
    const rect = scrollEl.getBoundingClientRect();
    const lanesVp = Math.max(1, scrollEl.clientWidth - headWidth);
    const pointerX = Math.max(0, Math.min(lanesVp, event.clientX - (rect.left + headWidth)));
    const oldPx = timelineViewport.pxPerSec;
    const anchorSec = (scrollEl.scrollLeft + pointerX) / Math.max(1, oldPx);
    let newPx = oldPx;
    flushSync(() => { newPx = timelineViewport.setPxPerSec(oldPx * factor); });
    scrollEl.scrollLeft = Math.max(0, anchorSec * newPx - pointerX);
    onSync();
  } else if (
    event.altKey ||
    (scrollEl.scrollHeight <= scrollEl.clientHeight && Math.abs(event.deltaY) > Math.abs(event.deltaX))
  ) {
    event.preventDefault();
    scrollEl.scrollLeft = Math.max(0, scrollEl.scrollLeft + normalizeWheelDelta(event));
    onSync();
  }
}

export function observeTimelineHeadWidth(
  rootEl: HTMLElement | null,
  setHeadWidth: (w: number) => void,
): (() => void) | undefined {
  if (!rootEl) return undefined;
  const apply = (width: number) => {
    setHeadWidth(timelineViewport.compactTrackHeaders ? 104 : computeTimelineHeadWidth(width));
  };
  apply(rootEl.clientWidth);
  const ro = new ResizeObserver((entries) => {
    for (const e of entries) apply(e.contentRect.width);
  });
  ro.observe(rootEl);
  return () => ro.disconnect();
}

export function observeTimelineViewportSize(
  scrollEl: HTMLElement | null,
  getHeadWidth: () => number,
  onResize: (w: number, h: number) => void,
): (() => void) | undefined {
  if (!scrollEl) return undefined;
  const sync = () => {
    onResize(Math.max(240, scrollEl.clientWidth - getHeadWidth()), Math.max(120, scrollEl.clientHeight));
  };
  sync();
  const ro = new ResizeObserver(sync);
  ro.observe(scrollEl);
  return () => ro.disconnect();
}
