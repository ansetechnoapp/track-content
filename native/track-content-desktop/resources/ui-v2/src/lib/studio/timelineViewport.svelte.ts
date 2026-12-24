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

/** Conteneur défilant de la timeline affichée, avec de quoi y situer un clip. */
export interface TimelineScrollHost {
  el: HTMLElement;
  headWidthPx: () => number;
  /** Ligne du clip dans le contenu défilant ; `null` si sa piste n'est pas affichée. */
  rowFor: (clipId: string, trackId: string) => { topPx: number; heightPx: number } | null;
  syncHScroll: () => void;
  /** Déplie le groupe ou réaffiche la piste qui cache ce clip. */
  unhideTrack?: (trackId: string) => void | Promise<void>;
}

/** Ligne d'un clip dans une pile de pistes canvas de hauteurs variables. */
export function canvasRowFor(
  tracks: Array<{ heightPx: number; clips: Array<{ id: string }> }>,
  clipId: string,
): { topPx: number; heightPx: number } | null {
  let topPx = 0;
  for (const track of tracks) {
    if (track.clips.some((c) => c.id === clipId)) return { topPx, heightPx: track.heightPx };
    topPx += track.heightPx;
  }
  return null;
}

class TimelineViewportStore {
  private hosts: TimelineScrollHost[] = [];

  pxPerSec = $state<number>(readStoredPxPerSec());
  scrollLeft = $state<number>(0);
  viewportWidthPx = $state<number>(0);
  compactTrackHeaders = $state<boolean>(readStoredCompactHeaders());

  /** La dernière timeline montée répond ; la précédente reprend la main quand elle se ferme. */
  registerScrollContainer(host: TimelineScrollHost): () => void {
    this.hosts = [...this.hosts, host];
    return () => {
      this.hosts = this.hosts.filter((h) => h !== host);
    };
  }

  /** Déclare une timeline dont les lignes viennent directement de ses pistes canvas. */
  registerCanvasTracks(
    el: HTMLElement | null | undefined,
    headWidthPx: () => number,
    syncHScroll: () => void,
    tracks: () => Parameters<typeof canvasRowFor>[0],
  ): (() => void) | undefined {
    if (!el) return undefined;
    return this.registerScrollContainer({
      el,
      headWidthPx,
      syncHScroll,
      rowFor: (clipId) => canvasRowFor(tracks(), clipId),
    });
  }

  get scrollHost(): TimelineScrollHost | null {
    return this.hosts.at(-1) ?? null;
  }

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
