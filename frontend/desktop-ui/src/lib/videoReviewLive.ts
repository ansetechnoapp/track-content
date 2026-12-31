/**
 * Helpers purs pour la Salle de Projection Live & Revue Audio Seul (Lot VR1.3).
 * Déporté hors de `videoReviewStore.svelte.ts` pour respecter le plafond de modularité.
 */
import type { studio } from './studio.svelte';
type Composition = NonNullable<typeof studio.activeComp>;
import type { ReviewAnnotationPayload, ReviewAnnotationShape, ReviewComment, ReviewFilter } from './videoReviewTypes';

export interface PickedTargetClip {
  clipId: string;
  trackId: string;
  trackName: string;
  label: string;
  offsetInClipUs: number;
}

export interface ActiveTranscriptSegment {
  clipId: string;
  text: string;
  startUs: number;
  endUs: number;
}

function hasImageSequencers(comp: Composition): boolean {
  const seq = (comp as { image_sequencers?: unknown[] }).image_sequencers;
  return Array.isArray(seq) && seq.length > 0;
}

export function isCompositionAudioOnly(comp: Composition | null | undefined): boolean {
  if (!comp) return false;
  const hasVisual =
    (comp.video_clips?.length ?? 0) > 0 ||
    (comp.image_clips?.length ?? 0) > 0 ||
    (comp.text_clips?.length ?? 0) > 0 ||
    (comp.graphic_clips?.length ?? 0) > 0 ||
    (comp.quiz_clips?.length ?? 0) > 0 ||
    hasImageSequencers(comp);
  return !hasVisual && (comp.audio_clips?.length ?? 0) > 0;
}

export function hasAnyTimelineContent(comp: Composition | null | undefined): boolean {
  if (!comp) return false;
  return (
    (comp.audio_clips?.length ?? 0) > 0 ||
    (comp.video_clips?.length ?? 0) > 0 ||
    (comp.image_clips?.length ?? 0) > 0 ||
    (comp.text_clips?.length ?? 0) > 0 ||
    (comp.graphic_clips?.length ?? 0) > 0 ||
    (comp.quiz_clips?.length ?? 0) > 0 ||
    hasImageSequencers(comp)
  );
}

export function pickTopmostClipAtPoint(
  comp: Composition | null | undefined,
  playheadUs: number,
  xPct: number,
  yPct: number,
): PickedTargetClip | null {
  if (!comp) return null;
  const trackName = (trackId: string) =>
    comp.tracks?.find((t: { track_id: string; name: string }) => t.track_id === trackId)?.name ?? trackId;

  // 1. Vérifier d'abord les TextClip proches du point cliqué
  for (let i = (comp.text_clips?.length ?? 0) - 1; i >= 0; i -= 1) {
    const tc = comp.text_clips[i];
    if (playheadUs >= tc.start_us && playheadUs <= tc.start_us + tc.duration_us) {
      const tx = tc.x_percent ?? 50;
      const ty = tc.y_percent ?? 80;
      if (Math.abs(xPct - tx) <= 22 && Math.abs(yPct - ty) <= 14) {
        return {
          clipId: tc.clip_id,
          trackId: tc.track_id,
          trackName: trackName(tc.track_id),
          label: tc.text?.slice(0, 32) || 'Texte',
          offsetInClipUs: Math.max(0, playheadUs - tc.start_us),
        };
      }
    }
  }

  // 2. Sinon chercher le clip visuel actif le plus haut (quiz > graphic > image > video)
  const candidates: Array<{
    clip_id: string;
    track_id: string;
    label?: string;
    start_us: number;
    duration_us: number;
  }> = [
    ...(comp.video_clips ?? []),
    ...(comp.image_clips ?? []),
    ...(comp.graphic_clips ?? []),
    ...(comp.quiz_clips ?? []),
  ];

  for (let i = candidates.length - 1; i >= 0; i -= 1) {
    const c = candidates[i];
    if (playheadUs >= c.start_us && playheadUs <= c.start_us + c.duration_us) {
      return {
        clipId: c.clip_id,
        trackId: c.track_id,
        trackName: trackName(c.track_id),
        label: c.label || c.clip_id,
        offsetInClipUs: Math.max(0, playheadUs - c.start_us),
      };
    }
  }

  return null;
}

export function findActiveTranscriptSegment(
  comp: Composition | null | undefined,
  playheadUs: number,
): ActiveTranscriptSegment | null {
  if (!comp || !comp.text_clips?.length) return null;
  const hit = comp.text_clips.find(
    (tc: { start_us: number; duration_us: number }) =>
      playheadUs >= tc.start_us && playheadUs <= tc.start_us + tc.duration_us,
  );
  if (!hit || !hit.text?.trim()) return null;
  return {
    clipId: hit.clip_id,
    text: hit.text.trim(),
    startUs: hit.start_us,
    endUs: hit.start_us + hit.duration_us,
  };
}

export function normalizeAnnotationPayload(raw: unknown): ReviewAnnotationPayload | null {
  if (!raw || typeof raw !== 'object') return null;
  const obj = raw as Record<string, unknown>;
  if (Array.isArray(obj.shapes)) {
    const shapes = obj.shapes.filter(
      (s): s is ReviewAnnotationShape => Boolean(s && typeof s === 'object' && 'kind' in s),
    );
    return shapes.length > 0 ? { shapes } : null;
  }
  if (typeof obj.kind === 'string') {
    return { shapes: [obj as unknown as ReviewAnnotationShape] };
  }
  return null;
}

/** `format_timestamp` de `editing_studio_render_ui.rs` : `MM:SS.mmm` ou `HH:MM:SS.mmm`. */
export function formatTimestamp(seconds: number): string {
  const micros = Math.round(Math.max(0, seconds) * 1_000_000);
  const whole = Math.floor(micros / 1_000_000);
  const millis = Math.floor((micros % 1_000_000) / 1000);
  const pad = (value: number, size = 2): string => String(value).padStart(size, '0');
  if (whole >= 3600) {
    return `${pad(Math.floor(whole / 3600))}:${pad(Math.floor(whole / 60) % 60)}:${pad(whole % 60)}.${pad(millis, 3)}`;
  }
  return `${pad(Math.floor(whole / 60))}:${pad(whole % 60)}.${pad(millis, 3)}`;
}

/** `parse_timestamp` : secondes, `MM:SS.mmm` ou `HH:MM:SS.mmm`. */
export function parseTimestamp(value: string): number | null {
  const pieces = value.trim().split(':');
  if (pieces.length === 0 || pieces.length > 3) return null;
  const numbers: number[] = [];
  for (const piece of pieces) {
    const trimmed = piece.trim();
    if (!/^\d+(?:\.\d+)?$/.test(trimmed)) return null;
    numbers.push(Number(trimmed));
  }
  const [first, second, third] = numbers;
  const seconds =
    numbers.length === 1
      ? first
      : numbers.length === 2
        ? first * 60 + second
        : first * 3600 + second * 60 + third;
  return Number.isFinite(seconds) ? Math.max(0, seconds) : null;
}

/** `comment_matches_filter` — mêmes correspondances de statut que l’UI egui. */
export function commentMatchesFilter(comment: ReviewComment, filter: ReviewFilter): boolean {
  switch (filter) {
    case 'all':
      return true;
    case 'needs_correction':
      return comment.status === 'needs_correction';
    case 'in_progress':
      return comment.status === 'sent' || comment.status === 'in_progress';
    case 'to_verify':
      return comment.status === 'to_verify';
    case 'resolved':
      return comment.status === 'resolved';
    default:
      return true;
  }
}
