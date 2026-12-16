const STORAGE_PX_KEY = 'tc_ui_v2_timeline_px_per_sec';
const STORAGE_COMPACT_HEADERS_KEY = 'tc_ui_v2_timeline_compact_headers';
export const TIMELINE_MIN_PX_PER_SEC = 2;
export const TIMELINE_MAX_PX_PER_SEC = 600;
export const TIMELINE_DEFAULT_PX_PER_SEC = 48;

function readStoredPxPerSec(): number {
  try {
    const raw = Number(localStorage.getItem(STORAGE_PX_KEY));
    if (Number.isFinite(raw) && raw >= TIMELINE_MIN_PX_PER_SEC && raw <= TIMELINE_MAX_PX_PER_SEC) {
      return raw;
    }
  } catch {
    // ignore storage errors
  }
  return TIMELINE_DEFAULT_PX_PER_SEC;
}

function readStoredCompactHeaders(): boolean {
  try {
    return localStorage.getItem(STORAGE_COMPACT_HEADERS_KEY) === '1';
  } catch {
    return false;
  }
}

class TimelineViewportStore {
  pxPerSec = $state<number>(readStoredPxPerSec());
  scrollLeft = $state<number>(0);
  viewportWidthPx = $state<number>(0);
  compactTrackHeaders = $state<boolean>(readStoredCompactHeaders());

  setPxPerSec(next: number): number {
    if (!Number.isFinite(next)) return this.pxPerSec;
    const clamped = Math.max(TIMELINE_MIN_PX_PER_SEC, Math.min(TIMELINE_MAX_PX_PER_SEC, next));
    this.pxPerSec = clamped;
    try {
      localStorage.setItem(STORAGE_PX_KEY, String(Math.round(clamped * 100) / 100));
    } catch {
      // ignore storage errors
    }
    return clamped;
  }

  setScrollLeft(px: number): void {
    if (!Number.isFinite(px)) return;
    this.scrollLeft = Math.max(0, Math.round(px));
  }

  setViewportWidth(px: number): void {
    if (!Number.isFinite(px) || px <= 0) return;
    this.viewportWidthPx = Math.round(px);
  }

  toggleCompactTrackHeaders(): void {
    const next = !this.compactTrackHeaders;
    this.compactTrackHeaders = next;
    try {
      localStorage.setItem(STORAGE_COMPACT_HEADERS_KEY, next ? '1' : '0');
    } catch {
      // ignore storage errors
    }
  }

  fitDuration(durationUs: number, viewportWidthPx: number): number {
    const vp = Math.max(240, viewportWidthPx - 24);
    const totalSec = Math.max(5, durationUs / 1_000_000 + 2);
    const next = this.setPxPerSec(vp / totalSec);
    this.scrollLeft = 0;
    return next;
  }
}

export const timelineViewport = new TimelineViewportStore();
