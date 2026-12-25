import type { AudioClipPlaybackSpec } from '../../../lib/audioEngine';
import { formatTimecode, type ExtendedComposition } from '../../../lib/studio.svelte';

export type FramingMode = 'fit' | 'fill' | 'blur' | 'solid_color';

export function isVisualFramingClip(comp: ExtendedComposition | null, clipId: string): boolean {
  if (!comp || !clipId) return false;
  return (
    comp.video_clips.some((c) => c.clip_id === clipId) ||
    comp.image_clips.some((c) => c.clip_id === clipId) ||
    comp.quiz_clips.some((c) => c.clip_id === clipId)
  );
}

export function resolveFramingTargetIds(
  comp: ExtendedComposition | null,
  selectedClipId: string | null,
): string[] {
  if (!comp) return [];
  if (selectedClipId && isVisualFramingClip(comp, selectedClipId)) {
    return [selectedClipId];
  }
  return [
    ...comp.video_clips.map((c) => c.clip_id),
    ...comp.image_clips.map((c) => c.clip_id),
    ...comp.quiz_clips.map((c) => c.clip_id),
  ];
}

export function framingModeForClip(comp: ExtendedComposition | null, clipId: string): FramingMode {
  if (!comp || !clipId) return 'fit';
  const bg = String(comp.canvas_background_modes?.[clipId] ?? 'none').toLowerCase();
  if (bg === 'solidcolor' || bg === 'solid_color') return 'solid_color';
  const fit = String(
    comp.visual_fit_modes?.[clipId] ?? comp.video_fit_modes?.[clipId] ?? 'contain',
  ).toLowerCase();
  if (fit === 'cover') return 'fill';
  if (bg === 'blur') return 'blur';
  return 'fit';
}

export function isClipTrackLocked(comp: ExtendedComposition | null, clipId: string): boolean {
  if (!comp || !clipId) return false;
  const trackId =
    comp.video_clips?.find((c) => c.clip_id === clipId)?.track_id ??
    comp.image_clips?.find((c) => c.clip_id === clipId)?.track_id ??
    comp.quiz_clips?.find((c) => c.clip_id === clipId)?.track_id ??
    comp.text_clips?.find((c) => c.clip_id === clipId)?.track_id ??
    comp.graphic_clips?.find((c) => c.clip_id === clipId)?.track_id ??
    comp.audio_clips?.find((c) => c.clip_id === clipId)?.track_id;
  if (!trackId) return false;
  const track = comp.tracks?.find((t) => t.track_id === trackId);
  return Boolean(track?.locked);
}

export function buildAudioPlaybackSpecs(
  comp: ExtendedComposition | null,
  resolveUrl: (path: string) => string,
): AudioClipPlaybackSpec[] {
  if (!comp?.audio_clips?.length) return [];
  const disabled = new Set(comp.disabled_clip_ids ?? []);
  const mutedTracks = new Set(
    (comp.tracks ?? []).filter((t) => t.muted).map((t) => t.track_id),
  );
  const assetsById = new Map((comp.assets ?? []).map((a) => [a.asset_id, a]));
  const specs: AudioClipPlaybackSpec[] = [];

  for (const clip of comp.audio_clips) {
    if (disabled.has(clip.clip_id) || mutedTracks.has(clip.track_id)) continue;
    const asset = assetsById.get(clip.asset_id);
    if (!asset || asset.missing || !asset.path) continue;

    const muted = clip.gain <= 0.0001;
    const gainDb = muted ? -100 : 20 * Math.log10(clip.gain);
    const kind = (clip.kind ?? '').toLowerCase();
    let bus: 'voice' | 'music' | 'effects' = 'music';
    if (kind.includes('voice') || kind.includes('voix')) bus = 'voice';
    else if (kind.includes('sfx') || kind.includes('effect') || kind.includes('bruit')) bus = 'effects';

    specs.push({
      id: clip.clip_id,
      assetId: clip.asset_id,
      url: resolveUrl(asset.path),
      startUs: clip.start_us,
      endUs: clip.start_us + clip.duration_us,
      sourceStartUs: clip.source_in_us,
      gainDb,
      fadeInUs: clip.fade_in_us,
      fadeOutUs: clip.fade_out_us,
      muted,
      bus,
    });
  }
  return specs;
}

export function parseTimecodeToUs(raw: string, fps: number): number | null {
  const s = raw.trim();
  if (!s) return null;
  const safeFps = Math.max(1, fps || 30);

  const frameMatch = s.match(/^#?(\d+)f$/i) ?? s.match(/^#(\d+)$/) ?? s.match(/^img\s+(\d+)$/i);
  if (frameMatch) {
    const n = Number(frameMatch[1]);
    if (!Number.isFinite(n)) return null;
    const zeroBased = /^img\s+/i.test(s) ? Math.max(0, n - 1) : Math.max(0, n);
    return Math.round((zeroBased / safeFps) * 1_000_000);
  }

  const hmsMatch = s.match(/^(\d+):(\d{1,2}):(\d{1,2})(?:[.:](\d{1,3}))?$/);
  if (hmsMatch) {
    const h = Number(hmsMatch[1]);
    const m = Number(hmsMatch[2]);
    const sec = Number(hmsMatch[3]);
    const frac = hmsMatch[4] ?? '';
    if (m >= 60 || sec >= 60) return null;
    let extraUs = 0;
    if (frac.length === 3) extraUs = Number(frac) * 1000;
    else if (frac.length > 0) extraUs = Math.round((Number(frac) / safeFps) * 1_000_000);
    return (h * 3600 + m * 60 + sec) * 1_000_000 + extraUs;
  }

  const msMatch = s.match(/^(\d+):(\d{1,2})(?:\.(\d{1,3}))?$/);
  if (msMatch) {
    const m = Number(msMatch[1]);
    const sec = Number(msMatch[2]);
    const frac = msMatch[3] ?? '';
    if (sec >= 60) return null;
    let extraUs = 0;
    if (frac.length === 3) extraUs = Number(frac) * 1000;
    else if (frac.length === 2) extraUs = Math.round((Number(frac) / safeFps) * 1_000_000);
    else if (frac.length === 1) extraUs = Number(frac) * 100_000;
    return (m * 60 + sec) * 1_000_000 + extraUs;
  }

  if (/^\d+(?:\.\d+)?$/.test(s)) {
    const seconds = Number(s);
    if (!Number.isFinite(seconds) || seconds < 0) return null;
    return Math.round(seconds * 1_000_000);
  }

  return null;
}

export function formatTimecodeDisplay(us: number, fps: number, mode: 'timecode' | 'frames'): string {
  const safeUs = Math.max(0, us);
  const safeFps = Math.max(1, fps || 30);
  if (mode === 'frames') {
    return `Img ${Math.floor((safeUs / 1_000_000) * safeFps) + 1}`;
  }
  if (safeUs >= 3_600_000_000) {
    const totalSeconds = Math.floor(safeUs / 1_000_000);
    const hours = Math.floor(totalSeconds / 3600);
    const mins = Math.floor((totalSeconds % 3600) / 60);
    const secs = totalSeconds % 60;
    const frames = Math.floor(((safeUs % 1_000_000) / 1_000_000) * safeFps);
    return `${String(hours).padStart(2, '0')}:${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}.${String(frames).padStart(2, '0')}`;
  }
  return formatTimecode(safeUs, safeFps);
}

