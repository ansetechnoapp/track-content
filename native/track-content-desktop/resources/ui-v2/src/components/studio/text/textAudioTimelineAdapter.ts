import { PASSAGE_REVIEW_LABELS } from '../../../lib/catalog';
import type { ExtendedComposition, UnifiedClipRef } from '../../../lib/studio.svelte';
import type { ScriptPassage, TextAudioTimelineRow } from '../../../lib/textAudioTypes';
import type { CanvasHitTarget, CanvasTimelineClip, CanvasTimelineTrack } from '../timeline/timelineCanvasTypes';

export interface TextAudioDragPreview {
  clipId: string;
  mode: 'move' | 'trim-left' | 'trim-right';
  startX: number;
  originalStartUs: number;
  originalDurationUs: number;
  nextStartUs: number;
  nextDurationUs: number;
}

export function buildTextAudioCanvasTracks(params: {
  comp: ExtendedComposition | null;
  rows: TextAudioTimelineRow[];
  passages: ScriptPassage[];
  selectedPassageId: string | null;
  selectedClipId: string | null;
  playheadUs: number;
  dragPreview: TextAudioDragPreview | null;
}): CanvasTimelineTrack[] {
  const { comp, rows, passages, selectedPassageId, selectedClipId, playheadUs, dragPreview } = params;
  const tracks: CanvasTimelineTrack[] = [
    {
      id: '__passages__',
      label: `Passages (${passages.length})`,
      kind: 'markers',
      heightPx: 30,
      colorToken: '--warning',
      clips: passages.map((passage) => ({
        id: passage.passage_id,
        trackId: '__passages__',
        kind: 'script',
        startUs: Math.max(0, passage.start_us),
        durationUs: Math.max(1, passage.end_us - passage.start_us),
        label: passage.text.slice(0, 48) || 'Passage',
        badge: PASSAGE_REVIEW_LABELS[passage.review_state],
        colorToken: playheadUs >= passage.start_us && playheadUs < passage.end_us ? '--accent' : '--warning',
        selected: selectedPassageId === passage.passage_id,
      })),
    },
  ];

  for (const row of rows) {
    const track = comp?.tracks.find((t) => t.track_id === row.trackId);
    const rowClips: CanvasTimelineClip[] = [];
    if (comp) {
      const matches = (trackId: string, clipId: string) =>
        row.clipId ? row.clipId === clipId : row.trackId === trackId;
      for (const clip of comp.text_clips) {
        if (!matches(clip.track_id, clip.clip_id)) continue;
        const p = dragPreview?.clipId === clip.clip_id ? dragPreview : null;
        rowClips.push({
          id: clip.clip_id,
          trackId: row.id,
          kind: 'text',
          startUs: Math.max(0, p ? p.nextStartUs : clip.start_us),
          durationUs: Math.max(1, p ? p.nextDurationUs : clip.duration_us),
          label: clip.text || 'Texte',
          colorToken: '--track-text',
          selected: selectedClipId === clip.clip_id,
          locked: Boolean(track?.locked),
          muted: Boolean(track?.muted),
        });
      }
      for (const clip of comp.audio_clips) {
        if (!matches(clip.track_id, clip.clip_id)) continue;
        const asset = comp.assets.find((c) => c.asset_id === clip.asset_id);
        const p = dragPreview?.clipId === clip.clip_id ? dragPreview : null;
        rowClips.push({
          id: clip.clip_id,
          trackId: row.id,
          kind: 'audio',
          startUs: Math.max(0, p ? p.nextStartUs : clip.start_us),
          durationUs: Math.max(1, p ? p.nextDurationUs : clip.duration_us),
          label: clip.narration_text || asset?.name || 'Audio',
          colorToken: '--track-audio',
          selected: selectedClipId === clip.clip_id,
          locked: Boolean(track?.locked),
          muted: Boolean(track?.muted),
        });
      }
    }
    const isAudioRow =
      rowClips.some((c) => c.kind === 'audio') && !rowClips.some((c) => c.kind === 'text');
    tracks.push({
      id: row.id,
      label: row.label,
      kind: isAudioRow ? 'audio' : 'text',
      heightPx: 36,
      locked: Boolean(track?.locked),
      muted: Boolean(track?.muted),
      hidden: track ? !track.visible : false,
      colorToken: isAudioRow ? '--track-audio' : '--track-text',
      clips: rowClips,
    });
  }

  tracks.push({ id: '__new_track__', label: '+ Nouvelle piste texte', kind: 'text', heightPx: 28, clips: [] });
  return tracks;
}

export function createTextAudioDrag(
  target: CanvasHitTarget,
  clientX: number,
  allClips: UnifiedClipRef[],
): TextAudioDragPreview | null {
  if (target.trackId === '__passages__' || !target.clipId) return null;
  const clip = allClips.find((c) => c.clipId === target.clipId);
  if (!clip) return null;
  const mode = target.kind === 'trim_left' ? 'trim-left' : target.kind === 'trim_right' ? 'trim-right' : 'move';
  return {
    clipId: clip.clipId,
    mode,
    startX: clientX,
    originalStartUs: clip.startUs,
    originalDurationUs: clip.durationUs,
    nextStartUs: clip.startUs,
    nextDurationUs: clip.durationUs,
  };
}

export function updateTextAudioDrag(
  drag: TextAudioDragPreview,
  clientX: number,
  pxPerSecond: number,
  snappingPx: number,
): TextAudioDragPreview {
  const deltaPx = clientX - drag.startX;
  const snapped = snappingPx > 0 ? Math.round(deltaPx / snappingPx) * snappingPx : deltaPx;
  const deltaUs = Math.round((snapped / Math.max(1, pxPerSecond)) * 1_000_000);
  if (drag.mode === 'move') return { ...drag, nextStartUs: Math.max(0, drag.originalStartUs + deltaUs) };
  if (drag.mode === 'trim-left') {
    const clamped = Math.min(drag.originalStartUs + drag.originalDurationUs - 100_000, Math.max(0, drag.originalStartUs + deltaUs));
    return { ...drag, nextStartUs: clamped, nextDurationUs: drag.originalDurationUs + (drag.originalStartUs - clamped) };
  }
  return { ...drag, nextDurationUs: Math.max(100_000, drag.originalDurationUs + deltaUs) };
}

export function formatTextAudioPill(
  selectedPassage: ScriptPassage | null,
  selectedClip: UnifiedClipRef | null,
): string {
  if (selectedPassage) return `Passage · « ${selectedPassage.text.slice(0, 34)} »`;
  if (selectedClip) return `Clip ${selectedClip.kind === 'text' ? 'texte' : 'audio'} · « ${selectedClip.label.slice(0, 34)} »`;
  return 'Aucune sélection';
}
