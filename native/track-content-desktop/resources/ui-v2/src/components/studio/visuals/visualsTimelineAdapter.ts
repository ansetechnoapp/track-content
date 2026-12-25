import { bridge } from '../../../lib/ipc';
import { studio, type ExtendedComposition, type UnifiedClipRef } from '../../../lib/studio.svelte';
import { visuals } from '../../../lib/visualsStore.svelte';
import type { ScriptVisualCandidate, ScriptVisualPassage, ScriptVisualPlacement } from '../../../lib/visualsTypes';
import type { CanvasHitTarget, CanvasTimelineClip, CanvasTimelineTrack } from '../timeline/timelineCanvasTypes';
import { candidatePreviewUrl, findVoiceTrackAndClips, formatVisualsDeltaSec } from './visualsTimelineHelpers';

export const VIS_DRAG_MIME = 'application/x-tc-visual-candidate';
export type VisualsVoiceInfo = ReturnType<typeof findVoiceTrackAndClips>;
export type TimedPassage = ScriptVisualPassage & { start_us: number; end_us: number };

export type VisualsDragState =
  | { kind: 'passage'; id: string; mode: 'move' | 'trim-left' | 'trim-right'; startX: number; origStart: number; origEnd: number; previewStart: number; previewEnd: number }
  | { kind: 'placement'; id: string; mode: 'move' | 'trim-left' | 'trim-right'; startX: number; origStart: number; origEnd: number; origSourceIn: number; previewStart: number; previewEnd: number; previewSourceIn: number }
  | { kind: 'clip'; id: string; mode: 'move' | 'trim-left' | 'trim-right'; startX: number; origStart: number; origDuration: number; previewStart: number; previewDuration: number };

export function parseVisualsCandidateDrag(event: DragEvent): { candidateId: string; label: string; kind: string; localPath: string } | null {
  const raw = event.dataTransfer?.getData(VIS_DRAG_MIME);
  if (!raw) return null;
  try { return JSON.parse(raw); } catch { return null; }
}

export function startVisualsDragFromHit(params: {
  target: CanvasHitTarget;
  clientX: number;
  scriptTrackLocked: boolean;
  researchTrackLocked: boolean;
  timedPassages: TimedPassage[];
  placements: ScriptVisualPlacement[];
  tracks: Array<{ track_id: string; locked: boolean }>;
  allClips: UnifiedClipRef[];
}): VisualsDragState | null {
  const { target, clientX, scriptTrackLocked, researchTrackLocked, timedPassages, placements, tracks, allClips } = params;
  if (!target.clipId) return null;
  const mode = target.kind === 'trim_left' ? 'trim-left' : target.kind === 'trim_right' ? 'trim-right' : 'move';
  if (target.trackId === '__prep_passages__' && !scriptTrackLocked) {
    const p = timedPassages.find((i) => i.passage_id === target.clipId);
    if (p) return { kind: 'passage', id: p.passage_id, mode, startX: clientX, origStart: p.start_us, origEnd: p.end_us, previewStart: p.start_us, previewEnd: p.end_us };
  }
  if (target.trackId === '__prep_research__' && !researchTrackLocked) {
    const pl = placements.find((i) => i.placement_id === target.clipId);
    if (pl) return { kind: 'placement', id: pl.placement_id, mode, startX: clientX, origStart: pl.start_us, origEnd: pl.end_us, origSourceIn: pl.source_in_us, previewStart: pl.start_us, previewEnd: pl.end_us, previewSourceIn: pl.source_in_us };
  }
  if (target.trackId !== '__prep_voice__') {
    const tr = tracks.find((t) => t.track_id === target.trackId);
    const c = allClips.find((i) => i.clipId === target.clipId);
    if (c && !tr?.locked) return { kind: 'clip', id: c.clipId, mode, startX: clientX, origStart: c.startUs, origDuration: c.durationUs, previewStart: c.startUs, previewDuration: c.durationUs };
  }
  return null;
}

export function handleVisualsCanvasSelect(
  t: CanvasHitTarget | null,
  ev: PointerEvent,
  timedPassages: TimedPassage[],
  snap: (rawUs: number) => number,
  clearSnap: () => void,
): void {
  if (!t || t.kind === 'empty_track') {
    if (t) studio.seek(t.timeUs);
    studio.selectClip(null);
    visuals.selectedPlacementId = null;
    return;
  }
  if (t.trackId === '__prep_passages__' && t.clipId) {
    const p = timedPassages.find((i) => i.passage_id === t.clipId);
    if (p) { visuals.selectPassage(p.passage_id); studio.seek(p.start_us); }
    return;
  }
  if (t.trackId === '__prep_research__' && t.clipId) {
    visuals.selectPlacement(t.clipId);
    if (studio.toolMode === 'split') {
      const us = ev.ctrlKey ? t.timeUs : snap(t.timeUs);
      clearSnap();
      void visuals.splitSelectedPlacement(us);
    }
    return;
  }
  if (t.trackId !== '__prep_voice__' && t.clipId) {
    visuals.selectedPlacementId = null;
    studio.selectClip(t.clipId, false);
    if (studio.toolMode === 'split') {
      const us = ev.ctrlKey ? t.timeUs : snap(t.timeUs);
      clearSnap();
      void studio.splitClipAtTime(t.clipId, us);
    }
  }
}

export function commitVisualsDrag(d: VisualsDragState | null): void {
  if (!d) return;
  if (d.kind === 'passage' && (d.previewStart !== d.origStart || d.previewEnd !== d.origEnd)) {
    void visuals.apply([{ op: 'set_passage_timing', passage_id: d.id, start_us: d.previewStart, end_us: d.previewEnd }]);
  } else if (d.kind === 'placement' && (d.previewStart !== d.origStart || d.previewEnd !== d.origEnd)) {
    void visuals.apply([{ op: 'set_placement_bounds', placement_id: d.id, start_us: d.previewStart, end_us: d.previewEnd, source_in_us: d.previewSourceIn }]);
  } else if (d.kind === 'clip' && (d.previewStart !== d.origStart || d.previewDuration !== d.origDuration)) {
    void studio.moveOrTrimClip(d.id, { startUs: d.previewStart, durationUs: d.previewDuration });
  }
}

export function handleVisualsCanvasDrop(
  t: CanvasHitTarget | null,
  ev: DragEvent,
  timedPassages: TimedPassage[],
  tracks: Array<{ track_id: string; locked: boolean }>,
  snap: (rawUs: number) => number,
  clearSnap: () => void,
): void {
  const payload = parseVisualsCandidateDrag(ev);
  clearSnap();
  if (!payload || !t) return;
  if (t.trackId === '__prep_passages__' && t.clipId) {
    const p = timedPassages.find((i) => i.passage_id === t.clipId);
    if (p) void visuals.apply([{ op: 'create_placement_from_passage', passage_id: p.passage_id, candidate_id: payload.candidateId, start_us: p.start_us, end_us: p.end_us }]);
    return;
  }
  if (t.trackId === '__prep_research__') {
    const us = snap(t.timeUs); clearSnap();
    const hit = timedPassages.find((p) => us >= p.start_us && us <= p.end_us);
    void visuals.apply([hit ? { op: 'create_placement_from_passage', passage_id: hit.passage_id, candidate_id: payload.candidateId, start_us: hit.start_us, end_us: hit.end_us } : { op: 'create_free_placement', candidate_id: payload.candidateId, start_us: us, end_us: us + 3_000_000 }]);
    return;
  }
  const tr = tracks.find((x) => x.track_id === t.trackId);
  if (tr && !tr.locked && payload.localPath) {
    void studio.insertMediaAsset({ sourcePath: payload.localPath, kind: payload.kind === 'video' ? 'video' : 'image', startUs: snap(t.timeUs), trackId: tr.track_id });
    clearSnap();
  }
}

export function buildVisualsCanvasTracks(params: {
  comp: ExtendedComposition | null;
  allClips: UnifiedClipRef[];
  selectedClipIds: string[];
  preparationExpanded: boolean;
  scriptTrackLocked: boolean;
  scriptTrackVisible: boolean;
  researchTrackLocked: boolean;
  researchTrackVisible: boolean;
  selectedPassageId: string | null;
  selectedPlacementId: string | null;
  timedPassages: TimedPassage[];
  placements: ScriptVisualPlacement[];
  candidates: ScriptVisualCandidate[];
  voiceInfo: VisualsVoiceInfo;
  waveformMap: Record<string, number[]>;
  dragging: VisualsDragState | null;
}): CanvasTimelineTrack[] {
  const { comp, allClips, selectedClipIds, preparationExpanded, scriptTrackLocked, scriptTrackVisible, researchTrackLocked, researchTrackVisible, selectedPassageId, selectedPlacementId, timedPassages, placements, candidates, voiceInfo, waveformMap, dragging } = params;
  const out: CanvasTimelineTrack[] = [];
  if (preparationExpanded) {
    out.push({
      id: '__prep_passages__', label: 'Script / Passages', kind: 'text', heightPx: 38, locked: scriptTrackLocked, hidden: !scriptTrackVisible, colorToken: '--success',
      clips: timedPassages.map((p) => {
        const a = dragging?.kind === 'passage' && dragging.id === p.passage_id ? dragging : null;
        const ill = placements.some((pl) => pl.passage_ids.includes(p.passage_id));
        const s = a ? a.previewStart : p.start_us; const e = a ? a.previewEnd : p.end_us;
        return { id: p.passage_id, trackId: '__prep_passages__', kind: 'script', startUs: Math.max(0, s), durationUs: Math.max(1, e - s), label: p.text, colorToken: ill ? '--success' : '--warning', dashed: !ill, selected: selectedPassageId === p.passage_id, locked: scriptTrackLocked };
      }),
    });
    out.push({
      id: '__prep_voice__', label: 'Voix · Waveform', kind: 'audio', heightPx: 38, locked: Boolean(voiceInfo.track?.locked), muted: Boolean(voiceInfo.track?.muted), colorToken: '--accent',
      clips: voiceInfo.clips.map((vc) => ({ id: vc.clipId, trackId: '__prep_voice__', kind: 'voice', startUs: Math.max(0, vc.startUs), durationUs: Math.max(1, vc.durationUs), label: vc.label, colorToken: '--accent', waveformPeaks: vc.path ? waveformMap[vc.path] : undefined, locked: true })),
    });
    out.push({
      id: '__prep_research__', label: 'Visuels · Recherche', kind: 'video', heightPx: 42, locked: researchTrackLocked, hidden: !researchTrackVisible, colorToken: '--track-video',
      clips: placements.map((pl) => {
        const a = dragging?.kind === 'placement' && dragging.id === pl.placement_id ? dragging : null;
        const s = a ? a.previewStart : pl.start_us; const e = a ? a.previewEnd : pl.end_us;
        const cand = candidates.find((c) => c.candidate_id === pl.candidate_id) ?? null;
        return {
          id: pl.placement_id, trackId: '__prep_research__', kind: 'visual', startUs: Math.max(0, s), durationUs: Math.max(1, e - s),
          label: cand?.label ?? pl.candidate_id,
          sublabel: a && a.previewStart !== a.origStart ? `Δ ${formatVisualsDeltaSec(a.previewStart - a.origStart)}` : undefined,
          badge: pl.review_state === 'approved' ? 'VALIDÉ' : pl.review_state === 'reserved' ? 'RÉSERVÉ' : 'PROPOSÉ',
          colorToken: pl.review_state === 'approved' ? '--success' : pl.review_state === 'reserved' ? '--accent' : '--warning',
          thumbUrl: candidatePreviewUrl(cand, (p) => bridge.mediaUrl(p)) || undefined,
          selected: selectedPlacementId === pl.placement_id, locked: researchTrackLocked,
        };
      }),
    });
  }
  for (const track of comp?.tracks ?? []) {
    const trackClips: CanvasTimelineClip[] = allClips.filter((c) => c.trackId === track.track_id).map((c) => {
      const a = dragging?.kind === 'clip' && dragging.id === c.clipId ? dragging : null;
      const asset = c.assetId ? comp?.assets?.find((x) => x.asset_id === c.assetId) : null;
      const audioClip = c.kind === 'audio' ? comp?.audio_clips?.find((ac) => ac.clip_id === c.clipId) : undefined;
      return {
        id: c.clipId, trackId: track.track_id, kind: c.kind === 'audio' ? 'audio' : c.kind === 'text' ? 'text' : c.kind === 'image' ? 'image' : 'video',
        startUs: Math.max(0, a ? a.previewStart : c.startUs), durationUs: Math.max(1, a ? a.previewDuration : c.durationUs), label: c.label,
        thumbUrl: c.kind === 'image' && asset?.path ? bridge.mediaUrl(asset.path, asset.sha256 ? asset.sha256.slice(0, 12) : comp?.revision) : undefined,
        waveformPeaks: c.kind === 'audio' && asset?.path ? waveformMap[asset.path] : undefined,
        sourceInUs: audioClip?.source_in_us ?? 0,
        assetDurationUs: asset?.duration_us ?? 0,
        waveformGain: audioClip?.gain ?? 1,
        fades: audioClip ? { inUs: audioClip.fade_in_us, outUs: audioClip.fade_out_us } : undefined,
        colorToken: c.kind === 'audio' ? '--track-audio' : c.kind === 'text' ? '--track-text' : '--track-video',
        selected: selectedClipIds.includes(c.clipId), locked: track.locked, muted: track.muted,
      };
    });
    out.push({ id: track.track_id, label: track.name, kind: 'video', heightPx: 36, locked: track.locked, muted: track.muted, hidden: !track.visible, clips: trackClips });
  }
  return out;
}

export function stepVisualsDrag(dragging: VisualsDragState, clientX: number, pxPerSec: number, snap: (rawUs: number, ip?: string, is?: string) => number): VisualsDragState {
  const deltaUs = Math.round(((clientX - dragging.startX) / Math.max(1, pxPerSec)) * 1_000_000);
  if (dragging.kind === 'passage') {
    const span = dragging.origEnd - dragging.origStart;
    if (dragging.mode === 'move') { const s = snap(Math.max(0, dragging.origStart + deltaUs), undefined, dragging.id); return { ...dragging, previewStart: s, previewEnd: s + span }; }
    if (dragging.mode === 'trim-left') return { ...dragging, previewStart: Math.min(dragging.origEnd - 100_000, snap(Math.max(0, dragging.origStart + deltaUs), undefined, dragging.id)) };
    return { ...dragging, previewEnd: Math.max(dragging.origStart + 100_000, snap(dragging.origEnd + deltaUs, undefined, dragging.id)) };
  }
  if (dragging.kind === 'placement') {
    const span = dragging.origEnd - dragging.origStart;
    if (dragging.mode === 'move') { const s = snap(Math.max(0, dragging.origStart + deltaUs), dragging.id); return { ...dragging, previewStart: s, previewEnd: s + span }; }
    if (dragging.mode === 'trim-left') { const s = Math.min(dragging.origEnd - 100_000, snap(Math.max(0, dragging.origStart + deltaUs), dragging.id)); return { ...dragging, previewStart: s, previewSourceIn: Math.max(0, dragging.origSourceIn + (s - dragging.origStart)) }; }
    return { ...dragging, previewEnd: Math.max(dragging.origStart + 100_000, snap(dragging.origEnd + deltaUs, dragging.id)) };
  }
  if (dragging.mode === 'move') return { ...dragging, previewStart: snap(Math.max(0, dragging.origStart + deltaUs)) };
  if (dragging.mode === 'trim-left') { const s = Math.min(dragging.origStart + dragging.origDuration - 100_000, snap(Math.max(0, dragging.origStart + deltaUs))); return { ...dragging, previewStart: s, previewDuration: dragging.origDuration + (dragging.origStart - s) }; }
  return { ...dragging, previewDuration: Math.max(dragging.origStart + 100_000, snap(dragging.origStart + dragging.origDuration + deltaUs)) - dragging.origStart };
}
