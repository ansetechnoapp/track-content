const STORAGE_PX_KEY = 'tc_ui_v2_timeline_px_per_sec';
const STORAGE_COMPACT_HEADERS_KEY = 'tc_ui_v2_timeline_compact_headers';
const STORAGE_TRACK_DENSITY_KEY = 'tc_ui_v2_timeline_track_density';
const STORAGE_HIDE_EMPTY_KEY = 'tc_ui_v2_timeline_hide_empty';
const STORAGE_FOLLOW_PLAYHEAD_KEY = 'tc_ui_v2_timeline_follow_playhead';
const STORAGE_OVERVIEW_BAR_KEY = 'tc_ui_v2_timeline_overview_bar';

export type TrackDensityMode = 'compact' | 'standard' | 'comfort';

export const TIMELINE_MIN_PX_PER_SEC = 1;
export const TIMELINE_MAX_PX_PER_SEC = 800;
export const TIMELINE_DEFAULT_PX_PER_SEC = 48;

export const TRACK_DENSITY_HEIGHT_PX: Record<TrackDensityMode, number> = {
  compact: 28,
  standard: 36,
  comfort: 52,
};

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

function readStoredBool(key: string, fallback: boolean): boolean {
  try {
    const raw = localStorage.getItem(key);
    if (raw === null) return fallback;
    return raw === '1';
  } catch {
    return fallback;
  }
}

function writeStoredBool(key: string, value: boolean): void {
  try {
    localStorage.setItem(key, value ? '1' : '0');
  } catch {
    // ignore storage errors
  }
}

function readStoredTrackDensity(): TrackDensityMode {
  try {
    const raw = localStorage.getItem(STORAGE_TRACK_DENSITY_KEY);
    if (raw === 'compact' || raw === 'standard' || raw === 'comfort') return raw;
  } catch {
    // ignore storage errors
  }
  return 'standard';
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
  compactTrackHeaders = $state<boolean>(readStoredBool(STORAGE_COMPACT_HEADERS_KEY, false));
  trackDensity = $state<TrackDensityMode>(readStoredTrackDensity());
  hideEmptyTracks = $state<boolean>(readStoredBool(STORAGE_HIDE_EMPTY_KEY, false));
  followPlayhead = $state<boolean>(readStoredBool(STORAGE_FOLLOW_PLAYHEAD_KEY, true));
  showOverviewBar = $state<boolean>(readStoredBool(STORAGE_OVERVIEW_BAR_KEY, true));

  get rowHeightPx(): number {
    return TRACK_DENSITY_HEIGHT_PX[this.trackDensity];
  }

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
    writeStoredBool(STORAGE_COMPACT_HEADERS_KEY, next);
  }

  setTrackDensity(next: TrackDensityMode): void {
    this.trackDensity = next;
    try {
      localStorage.setItem(STORAGE_TRACK_DENSITY_KEY, next);
    } catch {
      // ignore storage errors
    }
  }

  cycleTrackDensity(): void {
    const order: TrackDensityMode[] = ['compact', 'standard', 'comfort'];
    const idx = order.indexOf(this.trackDensity);
    this.setTrackDensity(order[(idx + 1) % order.length]);
  }

  setHideEmptyTracks(next: boolean): void {
    this.hideEmptyTracks = next;
    writeStoredBool(STORAGE_HIDE_EMPTY_KEY, next);
  }

  toggleHideEmptyTracks(): void {
    this.setHideEmptyTracks(!this.hideEmptyTracks);
  }

  setFollowPlayhead(next: boolean): void {
    this.followPlayhead = next;
    writeStoredBool(STORAGE_FOLLOW_PLAYHEAD_KEY, next);
  }

  toggleFollowPlayhead(): void {
    this.setFollowPlayhead(!this.followPlayhead);
  }

  setShowOverviewBar(next: boolean): void {
    this.showOverviewBar = next;
    writeStoredBool(STORAGE_OVERVIEW_BAR_KEY, next);
  }

  toggleShowOverviewBar(): void {
    this.setShowOverviewBar(!this.showOverviewBar);
  }

  ensurePlayheadVisibleOnPlayback(playheadUs: number, isDragging: boolean): void {
    if (!this.followPlayhead || isDragging) return;
    const host = this.scrollHost;
    if (!host) return;
    const lanesVp = Math.max(120, host.el.clientWidth - host.headWidthPx());
    const playheadPx = (Math.max(0, playheadUs) / 1_000_000) * this.pxPerSec;
    const curLeft = host.el.scrollLeft;
    if (playheadPx > curLeft + lanesVp * 0.92 || playheadPx < curLeft) {
      host.el.scrollLeft = Math.max(0, Math.round(playheadPx - lanesVp * 0.12));
      host.syncHScroll();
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
