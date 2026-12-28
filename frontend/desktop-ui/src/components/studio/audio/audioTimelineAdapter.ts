import { bridge } from '../../../lib/ipc';
import { audioKindKey } from '../../../lib/audio.svelte';
import type { AudioClipFull, AudioMeterSnapshot, AudioTreatment } from '../../../lib/audioTypes';
import type { Composition } from '../../../lib/types';
import type { CanvasHitTarget, CanvasTimelineClip, CanvasTimelineTrack } from '../timeline/timelineCanvasTypes';
import { extractFastWaveformPeaks, fetchNativeAudioPeaks } from './audioWaveformFast';

export const AUDIO_REF_HEIGHT = 28;
export const AUDIO_CUES_HEIGHT = 32;
export const AUDIO_SNAP_PX = 6;
const WAVEFORM_BINS = 1024;
const MAX_DECODE_BYTES = 30 * 1024 * 1024;

export type AudioDragMode = 'move' | 'trim-left' | 'trim-right' | 'fade-in' | 'fade-out';

export interface AudioDragState {
  clipId: string;
  mode: AudioDragMode;
  startX: number;
  startStart: number;
  startDuration: number;
  startSourceIn: number;
  startFadeIn: number;
  startFadeOut: number;
  deltaUs: number;
}

export interface AudioEnvelopeDragState {
  clipId: string;
  index: number;
  startY: number;
  startGain: number;
  points: Array<{ time_us: number; gain: number }>;
}

export function formatAudioClock(durationUs: number): string {
  const totalSeconds = Math.max(0, Math.floor(durationUs / 1_000_000));
  return `${String(Math.floor(totalSeconds / 60)).padStart(2, '0')}:${String(totalSeconds % 60).padStart(2, '0')}`;
}

export function computeAudioMeterLevel(meter: AudioMeterSnapshot | null | undefined, bus: 'voice' | 'music' | 'effects'): number {
  const entry = meter?.[bus];
  if (!entry || !meter?.available) return 0;
  const peak = Math.max(entry.peakLeft, entry.peakRight);
  return Math.min(1, Math.max(0, (20 * Math.log10(Math.max(peak, 0.0001)) + 60) / 66));
}

export function computeAudioClipDraft(clip: AudioClipFull, drag: AudioDragState | null) {
  if (!drag || drag.clipId !== clip.clip_id) {
    return { startUs: clip.start_us, durationUs: clip.duration_us, sourceInUs: clip.source_in_us, fadeInUs: clip.fade_in_us, fadeOutUs: clip.fade_out_us };
  }
  const d = drag.deltaUs;
  if (drag.mode === 'move') return { startUs: Math.max(0, drag.startStart + d), durationUs: drag.startDuration, sourceInUs: drag.startSourceIn, fadeInUs: clip.fade_in_us, fadeOutUs: clip.fade_out_us };
  if (drag.mode === 'trim-left') {
    const a = Math.min(Math.max(d, -drag.startStart), drag.startDuration - 100_000);
    return { startUs: Math.max(0, drag.startStart + a), durationUs: drag.startDuration - a, sourceInUs: Math.max(0, drag.startSourceIn + a), fadeInUs: clip.fade_in_us, fadeOutUs: clip.fade_out_us };
  }
  if (drag.mode === 'trim-right') return { startUs: drag.startStart, durationUs: Math.max(100_000, drag.startDuration + d), sourceInUs: drag.startSourceIn, fadeInUs: clip.fade_in_us, fadeOutUs: clip.fade_out_us };
  if (drag.mode === 'fade-in') return { startUs: clip.start_us, durationUs: clip.duration_us, sourceInUs: clip.source_in_us, fadeInUs: Math.min(clip.duration_us - clip.fade_out_us, Math.max(0, drag.startFadeIn + d)), fadeOutUs: clip.fade_out_us };
  return { startUs: clip.start_us, durationUs: clip.duration_us, sourceInUs: clip.source_in_us, fadeInUs: clip.fade_in_us, fadeOutUs: Math.min(clip.duration_us - clip.fade_in_us, Math.max(0, drag.startFadeOut - d)) };
}

export function buildAudioDragCommitPatch(clip: AudioClipFull, drag: AudioDragState): Record<string, number> {
  const draft = computeAudioClipDraft(clip, drag);
  const patch: Record<string, number> = {};
  if (drag.mode === 'move' || drag.mode === 'trim-left') patch.startUs = draft.startUs;
  if (drag.mode === 'move' || drag.mode === 'trim-left' || drag.mode === 'trim-right') patch.durationUs = draft.durationUs;
  if (drag.mode === 'trim-left') patch.sourceInUs = draft.sourceInUs;
  if (drag.mode === 'fade-in') patch.fadeInUs = draft.fadeInUs;
  if (drag.mode === 'fade-out') patch.fadeOutUs = draft.fadeOutUs;
  return patch;
}

export function startAudioDragFromHit(
  target: CanvasHitTarget,
  event: PointerEvent,
  clip: AudioClipFull,
  treatment: AudioTreatment,
): { drag: AudioDragState | null; envelopeDrag: AudioEnvelopeDragState | null } {
  if (target.kind === 'envelope_point' && target.pointId !== undefined) {
    const idx = Number(target.pointId);
    const points = (treatment.envelope ?? []).map((p) => ({ ...p }));
    if (points[idx]) {
      return { drag: null, envelopeDrag: { clipId: clip.clip_id, index: idx, startY: event.clientY, startGain: points[idx].gain, points } };
    }
  }
  const modeMap: Record<string, AudioDragMode> = { trim_left: 'trim-left', trim_right: 'trim-right', fade_in: 'fade-in', fade_out: 'fade-out' };
  return {
    drag: { clipId: clip.clip_id, mode: modeMap[target.kind] ?? 'move', startX: event.clientX, startStart: clip.start_us, startDuration: clip.duration_us, startSourceIn: clip.source_in_us, startFadeIn: clip.fade_in_us, startFadeOut: clip.fade_out_us, deltaUs: 0 },
    envelopeDrag: null,
  };
}

export function computeSnappedAudioDeltaUs(drag: AudioDragState, clientX: number, pxPerSec: number, autoSnap: boolean, playheadUs: number, clips: AudioClipFull[]): number {
  let deltaUs = ((clientX - drag.startX) / Math.max(1, pxPerSec)) * 1_000_000;
  if (autoSnap && (drag.mode === 'move' || drag.mode === 'trim-left')) {
    const snapUs = (AUDIO_SNAP_PX / Math.max(1, pxPerSec)) * 1_000_000;
    const target = drag.startStart + deltaUs;
    for (const edge of [0, Math.round(playheadUs), ...clips.map((c) => c.start_us), ...clips.map((c) => c.start_us + c.duration_us)]) {
      if (Math.abs(target - edge) < snapUs) { deltaUs = edge - drag.startStart; break; }
    }
  }
  return Math.round(deltaUs);
}

export async function decodeAudioWaveformPeaks(localPath: string, durationUs = 0): Promise<number[] | null> {
  const adaptiveBins =
    durationUs > 0
      ? Math.max(360, Math.min(8192, Math.ceil((durationUs / 1_000_000) * 20)))
      : WAVEFORM_BINS;
  const nativePeaks = await fetchNativeAudioPeaks(localPath, adaptiveBins, durationUs);
  if (nativePeaks && nativePeaks.length > 0) return nativePeaks;
  try {
    const res = await fetch(bridge.mediaUrl(localPath));
    if (!res.ok) return null;
    const buf = await res.arrayBuffer();
    const fast = extractFastWaveformPeaks(buf, WAVEFORM_BINS);
    if (fast) return fast;
    if (buf.byteLength >= MAX_DECODE_BYTES) return null;
    const AudioCtx = window.AudioContext || (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return null;
    const ctx = new AudioCtx();
    try {
      const ch = (await ctx.decodeAudioData(buf.slice(0))).getChannelData(0);
      const block = Math.max(1, Math.floor(ch.length / WAVEFORM_BINS));
      const bins: number[] = [];
      let maxP = 0.001;
      for (let i = 0; i < WAVEFORM_BINS; i += 1) {
        const s = i * block;
        const e = Math.min(ch.length, s + block);
        let p = 0;
        const step = Math.max(1, Math.floor((e - s) / 128));
        for (let j = s; j < e; j += step) { const a = Math.abs(ch[j]); if (a > p) p = a; }
        bins.push(p);
        if (p > maxP) maxP = p;
      }
      return bins.map((v) => Math.max(0.06, Math.min(1, v / maxP)));
    } finally {
      void ctx.close().catch(() => undefined);
    }
  } catch {
    return null;
  }
}

export function buildAudioCanvasTracks(params: {
  comp: Composition | null;
  clips: AudioClipFull[];
  passages: Array<{ passageId: string; startUs: number; endUs: number; text: string }>;
  rowHeight: number;
  selectedClipId: string | null;
  waveformPeaks: Record<string, number[]>;
  rowFlags: Partial<Record<'voice' | 'music' | 'effects', { muted?: boolean; solo?: boolean; locked?: boolean }>> | null | undefined;
  treatmentFor: (clipId: string) => AudioTreatment;
  drag: AudioDragState | null;
  envelopeDrag: AudioEnvelopeDragState | null;
}): CanvasTimelineTrack[] {
  const { comp, clips, passages, rowHeight, selectedClipId, waveformPeaks, rowFlags, treatmentFor, drag, envelopeDrag } = params;
  const refClips: CanvasTimelineClip[] = [
    ...(comp?.video_clips ?? []).map((clip) => ({
      id: clip.clip_id, trackId: '__ref__', kind: 'video' as const, startUs: Math.max(0, clip.start_us), durationUs: Math.max(1, clip.duration_us),
      label: comp?.assets.find((i) => i.asset_id === clip.asset_id)?.name ?? clip.clip_id, colorToken: '--track-video',
    })),
    ...(comp?.image_clips ?? []).map((clip) => {
      const a = comp?.assets.find((i) => i.asset_id === clip.asset_id);
      return { id: clip.clip_id, trackId: '__ref__', kind: 'image' as const, startUs: Math.max(0, clip.start_us), durationUs: Math.max(1, clip.duration_us), label: a?.name ?? clip.clip_id, thumbUrl: a?.path ? bridge.mediaUrl(a.path) : undefined, colorToken: '--track-video' };
    }),
  ].sort((a, b) => a.startUs - b.startUs);

  const cueClips: CanvasTimelineClip[] = passages.map((p) => ({
    id: p.passageId, trackId: '__cues__', kind: 'script', startUs: Math.max(0, p.startUs), durationUs: Math.max(1, p.endUs - p.startUs), label: p.text.slice(0, 42) || 'Passage', colorToken: '--warning',
  }));

  const buses: Array<{ id: 'voice' | 'music' | 'effects'; label: string; kind: 'voice' | 'music' | 'sfx'; token: string }> = [
    { id: 'voice', label: 'Voix', kind: 'voice', token: '--success' },
    { id: 'music', label: 'Musique', kind: 'music', token: '--accent' },
    { id: 'effects', label: 'Effets sonores', kind: 'sfx', token: '--warning' },
  ];

  return [
    { id: '__ref__', label: 'V1 · Frames', kind: 'reference', heightPx: AUDIO_REF_HEIGHT, colorToken: '--track-video', clips: refClips },
    { id: '__cues__', label: 'Passages (repère)', kind: 'markers', heightPx: AUDIO_CUES_HEIGHT, colorToken: '--warning', clips: cueClips },
    ...buses.map((bus) => {
      const flags = rowFlags?.[bus.id];
      return {
        id: bus.id, label: bus.label, kind: 'audio' as const, heightPx: rowHeight, locked: Boolean(flags?.locked), muted: Boolean(flags?.muted), colorToken: bus.token,
        clips: clips.filter((clip) => audioKindKey(clip.kind) === bus.id).map((clip) => {
          const draft = computeAudioClipDraft(clip, drag);
          const shade = treatmentFor(clip.clip_id);
          const asset = comp?.assets.find((i) => i.asset_id === clip.asset_id);
          const pts = envelopeDrag?.clipId === clip.clip_id ? envelopeDrag.points : (shade.envelope ?? []);
          const isShortClip = draft.durationUs < 2_000_000;
          return {
            id: clip.clip_id, trackId: bus.id, kind: bus.kind, startUs: Math.max(0, draft.startUs), durationUs: Math.max(1, draft.durationUs),
            label: `${shade.anchor && !isShortClip ? '⚓ ' : ''}${asset?.name ?? clip.clip_id}`,
            sublabel: isShortClip ? undefined : `${shade.ducking ? 'DUCK · ' : ''}${formatAudioClock(draft.durationUs)}`,
            badge: clip.voiceover_generation?.status === 'candidate' ? 'CANDIDAT' : undefined,
            colorToken: bus.token, selected: selectedClipId === clip.clip_id, locked: Boolean(flags?.locked), muted: Boolean(shade.muted || flags?.muted),
            candidate: clip.voiceover_generation?.status === 'candidate',
            waveformPeaks: asset?.path ? waveformPeaks[asset.path] : undefined,
            sourceInUs: draft.sourceInUs,
            assetDurationUs: asset?.duration_us ?? 0,
            waveformGain: clip.gain,
            fades: { inUs: draft.fadeInUs, outUs: draft.fadeOutUs },
            envelopePoints: pts.map((pt, idx) => ({ id: String(idx), timeUs: draft.startUs + pt.time_us, value: pt.gain })),
          };
        }),
      };
    }),
  ];
}
