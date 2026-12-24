/** Lien Aperçu ↔ Timeline : survol partagé et « montre-moi ce clip ».
 *  Le survol ne fait jamais d'appel au moteur ; il ne doit pas être lu dans la projection des pistes. */

import { tick } from 'svelte';
import { studio } from '../studio.svelte';
import { timelineViewport } from './timelineViewport.svelte';

export type SelectionOrigin = 'preview' | 'timeline' | 'inspector' | 'agent_feed' | 'diff_bar' | 'agent_live';

export interface SelectionTarget {
  compositionId: string;
  trackId: string | null;
  clipId: string;
  subElementId: string | null;
  origin: SelectionOrigin;
}

export interface HoveredTarget {
  clipId: string;
  subElementId: string | null;
  origin: 'preview' | 'timeline';
}

export interface RevealHaloState {
  clipId: string;
  startedAtMs: number;
  untilMs: number;
}

const DEFAULT_PULSE_MS = 900;
/** Part de la fenêtre laissée à gauche d'un clip ramené dans le champ. */
const REVEAL_LEFT_RATIO = 0.25;

class StudioSelectionSyncStore {
  hovered = $state.raw<HoveredTarget | null>(null);
  revealHalo = $state.raw<RevealHaloState | null>(null);
  /** Dernière cible choisie hors timeline, sous-élément compris. */
  lastTarget = $state.raw<SelectionTarget | null>(null);

  setHovered(next: HoveredTarget | null): void {
    const cur = this.hovered;
    if (cur === next) return;
    if (
      cur &&
      next &&
      cur.clipId === next.clipId &&
      cur.subElementId === next.subElementId &&
      cur.origin === next.origin
    ) {
      return;
    }
    this.hovered = next;
  }

  hoverFromTimeline(clipId: string | null): void {
    this.setHovered(clipId ? { clipId, subElementId: null, origin: 'timeline' } : null);
  }

  selectFromPreview(clipId: string, subElementId: string | null): void {
    this.select(clipId, 'preview', subElementId);
  }

  select(clipId: string, origin: SelectionOrigin, subElementId: string | null = null): void {
    this.lastTarget = {
      compositionId: studio.activeComp?.composition_id ?? '',
      trackId: studio.allClips.find((c) => c.clipId === clipId)?.trackId ?? null,
      clipId,
      subElementId,
      origin,
    };
  }
}

export const studioSelectionSync = new StudioSelectionSyncStore();

/** Ne défile que si le clip sort du champ, sur l'axe concerné seulement. */
function scrollClipIntoView(clipId: string): void {
  const host = timelineViewport.scrollHost;
  const clip = studio.allClips.find((c) => c.clipId === clipId);
  if (!host || !clip) return;
  const { el } = host;

  const row = host.rowFor(clip.clipId, clip.trackId);
  if (row) {
    const viewH = el.clientHeight;
    const bottom = row.topPx + row.heightPx;
    if (row.topPx < el.scrollTop) el.scrollTop = Math.max(0, row.topPx);
    else if (bottom > el.scrollTop + viewH) el.scrollTop = bottom - viewH;
  }

  const px = timelineViewport.pxPerSec;
  const viewW = Math.max(1, el.clientWidth - host.headWidthPx());
  const left = (clip.startUs / 1_000_000) * px;
  const right = left + (clip.durationUs / 1_000_000) * px;
  if (right <= el.scrollLeft || left >= el.scrollLeft + viewW) {
    el.scrollLeft = Math.max(0, left - viewW * REVEAL_LEFT_RATIO);
    host.syncHScroll();
  }
}

/** Ramène un clip sous les yeux dans la timeline et le fait luire un instant. */
export function revealClipInTimeline(
  clipId: string,
  opts: { pulseMs?: number; focusPlayhead?: boolean } = {},
): void {
  const clip = studio.allClips.find((c) => c.clipId === clipId);
  if (!clip) return;
  if (
    opts.focusPlayhead &&
    (studio.playheadUs < clip.startUs || studio.playheadUs >= clip.startUs + clip.durationUs)
  ) {
    studio.seek(clip.startUs);
  }
  const pulse = (): void => {
    const now = performance.now();
    studioSelectionSync.revealHalo = {
      clipId,
      startedAtMs: now,
      untilMs: now + (opts.pulseMs ?? DEFAULT_PULSE_MS),
    };
  };
  const host = timelineViewport.scrollHost;
  if (!host || host.rowFor(clip.clipId, clip.trackId) || !host.unhideTrack) {
    scrollClipIntoView(clipId);
    pulse();
    return;
  }
  // Piste repliée ou masquée : on la rouvre, puis on attend que la timeline l'ait affichée.
  void Promise.resolve(host.unhideTrack(clip.trackId))
    .then(() => tick())
    .then(() => {
      scrollClipIntoView(clipId);
      pulse();
    });
}
