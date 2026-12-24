/** Projection « plans » de Frame & Design : images et clips vidéo d'une chronologie. */
import type { TimelineImageEntry } from '../../../lib/frameReviewTypes';
import type { Composition, CompositionAsset, VideoClip } from '../../../lib/types';

export interface VideoPlan {
  kind: 'video';
  key: string;
  clip: VideoClip;
  asset: CompositionAsset;
  trackName: string;
  trackIndex: number;
  trackVisible: boolean;
  startUs: number;
}

export type TimelinePlan =
  | { kind: 'image'; key: string; entry: TimelineImageEntry; trackIndex: number; startUs: number }
  | VideoPlan;

export interface PlanFilter {
  trackId: string;
  visibleTracksOnly: boolean;
  query: string;
  sort: 'chronological' | 'by_track';
}

export function videoPlans(comp: Composition | null): VideoPlan[] {
  if (!comp) return [];
  const assets = new Map(comp.assets.map((asset) => [asset.asset_id, asset]));
  return comp.video_clips.flatMap((clip): VideoPlan[] => {
    const asset = assets.get(clip.asset_id);
    if (!asset) return [];
    const trackIndex = comp.tracks.findIndex((track) => track.track_id === clip.track_id);
    const track = comp.tracks[trackIndex];
    return [{
      kind: 'video',
      key: `video:${clip.clip_id}`,
      clip,
      asset,
      trackName: track?.name ?? 'Piste inconnue',
      trackIndex: track ? trackIndex : Number.MAX_SAFE_INTEGER,
      trackVisible: track?.visible ?? true,
      startUs: clip.start_us,
    }];
  });
}

/** Les images arrivent déjà filtrées par le backend ; les vidéos sont filtrées ici à l'identique. */
export function mergePlans(
  comp: Composition | null,
  images: TimelineImageEntry[],
  filter: PlanFilter,
): TimelinePlan[] {
  const query = filter.query.trim().toLowerCase();
  const videos = videoPlans(comp).filter(
    (plan) =>
      (!filter.trackId || plan.clip.track_id === filter.trackId) &&
      (!filter.visibleTracksOnly || plan.trackVisible) &&
      (!query || plan.asset.name.toLowerCase().includes(query) || plan.trackName.toLowerCase().includes(query)),
  );
  const trackIndexes = new Map(comp?.tracks.map((track, index) => [track.track_id, index]) ?? []);
  const plans: TimelinePlan[] = [
    ...images.map((entry): TimelinePlan => ({
      kind: 'image',
      key: `image:${entry.item_key}`,
      entry,
      trackIndex: trackIndexes.get(entry.track_id) ?? Number.MAX_SAFE_INTEGER,
      startUs: entry.start_us,
    })),
    ...videos,
  ];
  return plans.sort((a, b) => {
    const byStart = a.startUs - b.startUs;
    const byTrack = a.trackIndex - b.trackIndex;
    const order = filter.sort === 'by_track' ? byTrack || byStart : byStart || byTrack;
    return order || a.key.localeCompare(b.key);
  });
}

const covers = (startUs: number, durationUs: number, timeUs: number): boolean =>
  timeUs >= startUs && timeUs < startUs + durationUs;

/**
 * Identifiant du visuel que l'aperçu doit montrer : le clip sélectionné s'il vient d'être cliqué
 * (vidéo) ou s'il est sous la tête de lecture, sinon le visuel visible le plus haut à cet instant.
 */
export function focusedClipId(
  comp: Composition | null,
  playheadUs: number,
  selectedClipId: string | null,
  justSelected: boolean,
): string | null {
  if (!comp) return null;
  const selectedVideo = comp.video_clips.find((clip) => clip.clip_id === selectedClipId);
  if (selectedVideo && justSelected) return selectedVideo.clip_id;

  const spans = [
    ...comp.video_clips.map((c) => ({ id: c.clip_id, track: c.track_id, start: c.start_us, duration: c.duration_us })),
    ...comp.image_clips.map((c) => ({ id: c.clip_id, track: c.track_id, start: c.start_us, duration: c.duration_us })),
    ...(comp.image_sequencers ?? []).map((s) => ({
      id: s.instance_id,
      track: s.track_id,
      start: s.start_us,
      duration: (s.slots ?? []).reduce((total, slot) => total + Math.max(0, slot.duration_us), 0),
    })),
  ].filter((span) => covers(span.start, span.duration, playheadUs));
  if (spans.some((span) => span.id === selectedClipId)) return selectedClipId;

  const disabled = new Set(comp.disabled_clip_ids ?? []);
  // La première piste de la liste est celle du dessus.
  const order = (trackId: string) => comp.tracks.findIndex((track) => track.track_id === trackId);
  const top = spans
    .filter((span) => !disabled.has(span.id) && comp.tracks[order(span.track)]?.visible !== false)
    .sort((a, b) => order(a.track) - order(b.track))[0];
  return top?.id ?? selectedVideo?.clip_id ?? null;
}

export function imageEntryAt(
  entries: TimelineImageEntry[],
  clipId: string | null,
  playheadUs: number,
): TimelineImageEntry | null {
  return (
    entries.find((e) => e.select_clip_id === clipId && covers(e.start_us, e.duration_us, playheadUs)) ?? null
  );
}

export function sourceTimeSec(clip: VideoClip, playheadUs: number): number {
  const local = Math.max(0, Math.min(clip.duration_us - 1, playheadUs - clip.start_us));
  return (clip.source_in_us + local) / 1_000_000;
}

export function formatTime(us: number): string {
  const seconds = Math.max(0, us) / 1_000_000;
  const minutes = Math.floor(seconds / 60);
  return `${String(minutes).padStart(2, '0')}:${(seconds - minutes * 60).toFixed(1).padStart(4, '0')}`;
}
