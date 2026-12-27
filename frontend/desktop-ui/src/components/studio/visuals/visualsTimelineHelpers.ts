import type { ExtendedComposition } from '../../../lib/studio.svelte';
import type {
  ScriptVisualCandidate,
  ScriptVisualPassage,
  ScriptVisualPlacement,
} from '../../../lib/visualsTypes';

type CompositionTrack = ExtendedComposition['tracks'][number];

export function isAudioOnlyTrack(
  comp: ExtendedComposition | null,
  track: CompositionTrack,
): boolean {
  if (!comp) return /audio|voix|voice|musique|sfx/i.test(track.name);
  const hasVisual =
    comp.video_clips.some((c) => c.track_id === track.track_id) ||
    comp.image_clips.some((c) => c.track_id === track.track_id);
  if (hasVisual) return false;
  const hasAudio = comp.audio_clips.some((c) => c.track_id === track.track_id);
  return hasAudio || /audio|voix|voice|musique|sfx/i.test(track.name);
}

const STORAGE_HEIGHT_KEY = 'tc_ui_v2_visuals_tl_height';
const DEFAULT_HEIGHT_PX = 260;

export function candidateMediaPath(candidate: ScriptVisualCandidate | null): string {
  if (!candidate) return '';
  const rec = candidate as unknown as Record<string, unknown>;
  const raw =
    (typeof rec.localPath === 'string' && rec.localPath) ||
    (typeof rec.media_path === 'string' && rec.media_path) ||
    (typeof rec.local_path === 'string' && rec.local_path) ||
    '';
  return raw.trim();
}

export function candidatePreviewUrl(
  candidate: ScriptVisualCandidate | null,
  mediaUrlFn: (p: string) => string,
): string {
  const path = candidateMediaPath(candidate);
  if (path) return mediaUrlFn(path);
  if (
    candidate?.source_url &&
    /\.(png|jpe?g|webp|gif|svg)(\?|$)/i.test(candidate.source_url)
  ) {
    return candidate.source_url;
  }
  return '';
}

export function formatVisualsTimecode(us: number): string {
  const safe = Math.max(0, Math.round(us));
  const totalMs = Math.floor(safe / 1000);
  const ms = totalMs % 1000;
  const totalSec = Math.floor(totalMs / 1000);
  const sec = totalSec % 60;
  const min = Math.floor(totalSec / 60);
  return `${String(min).padStart(2, '0')}:${String(sec).padStart(2, '0')}.${String(ms).padStart(3, '0')}`;
}

export function formatVisualsShortSec(us: number | null | undefined): string {
  if (us === null || us === undefined || !Number.isFinite(us)) return '0.0s';
  return `${(Math.max(0, us) / 1_000_000).toFixed(1)}s`;
}

export function formatVisualsDeltaSec(us: number): string {
  const sec = us / 1_000_000;
  return `${sec >= 0 ? '+' : ''}${sec.toFixed(2)}s`;
}

export function computeVisualsTimelineEndUs(
  passages: ScriptVisualPassage[],
  placements: ScriptVisualPlacement[],
  compDurationUs: number,
): number {
  let maxUs = Math.max(0, compDurationUs || 0);
  for (const p of passages) {
    if (p.end_us !== null && p.end_us > maxUs) maxUs = p.end_us;
  }
  for (const pl of placements) {
    if (pl.review_state !== 'reserved' && pl.end_us > maxUs) maxUs = pl.end_us;
  }
  return Math.max(15_000_000, maxUs + 4_000_000);
}

export function computeVisualsTicks(
  totalSec: number,
  pxPerSec: number,
): Array<{ sec: number; major: boolean; label: string }> {
  const steps = [0.5, 1, 2, 5, 10, 15, 30, 60, 120];
  let step = steps[steps.length - 1];
  for (const s of steps) {
    if (s * pxPerSec >= 72) {
      step = s;
      break;
    }
  }
  const ticks: Array<{ sec: number; major: boolean; label: string }> = [];
  const minorCount = 4;
  const minorStep = step / minorCount;
  const approxTotal = Math.ceil(totalSec / minorStep);
  const useMinor = approxTotal <= 1600 && minorStep * pxPerSec >= 10;
  const inc = useMinor ? minorStep : step;
  const count = Math.ceil(totalSec / inc);
  for (let i = 0; i <= count; i += 1) {
    const sec = Math.round(i * inc * 1000) / 1000;
    const major = !useMinor || i % minorCount === 0;
    const mins = Math.floor(sec / 60);
    const rem = sec - mins * 60;
    const label = major
      ? mins > 0
        ? `${mins}:${rem < 10 ? '0' : ''}${Number.isInteger(rem) ? rem : rem.toFixed(1)}`
        : `${Number.isInteger(rem) ? rem : rem.toFixed(1)}s`
      : '';
    ticks.push({ sec, major, label });
  }
  return ticks;
}

export function snapVisualsUs(
  rawUs: number,
  opts: {
    enabled: boolean;
    pxPerSec: number;
    fps: number;
    playheadUs: number;
    passages: ScriptVisualPassage[];
    placements: ScriptVisualPlacement[];
    ignorePlacementId?: string;
    ignorePassageId?: string;
  },
): { us: number; guideUs: number | null } {
  const fps = Math.max(1, opts.fps || 30);
  const frameUs = 1_000_000 / fps;
  const clamped = Math.max(0, rawUs);
  const aligned = Math.round(clamped / frameUs) * frameUs;
  if (!opts.enabled) {
    return { us: Math.round(aligned), guideUs: null };
  }
  const thresholdUs = (8 / Math.max(2, opts.pxPerSec)) * 1_000_000;
  const targets: number[] = [0, Math.round(opts.playheadUs)];
  for (const p of opts.passages) {
    if (p.passage_id === opts.ignorePassageId) continue;
    if (p.start_us !== null) targets.push(p.start_us);
    if (p.end_us !== null) targets.push(p.end_us);
  }
  for (const pl of opts.placements) {
    if (pl.placement_id === opts.ignorePlacementId || pl.review_state === 'reserved') continue;
    targets.push(pl.start_us, pl.end_us);
  }
  let best = aligned;
  let bestDist = thresholdUs;
  let guideUs: number | null = null;
  for (const t of targets) {
    const d = Math.abs(clamped - t);
    if (d <= bestDist) {
      bestDist = d;
      best = t;
      guideUs = t;
    }
  }
  return { us: Math.round(best), guideUs };
}

export function resolveDefaultTransferTrackId(comp: ExtendedComposition | null): string {
  if (!comp || !comp.tracks.length) return '';
  const hasVisualOnTrack = (tid: string) =>
    comp.video_clips.some((c) => c.track_id === tid) ||
    comp.image_clips.some((c) => c.track_id === tid);
  const hasAudioOnTrack = (tid: string) =>
    comp.audio_clips.some((c) => c.track_id === tid);
  const hasAnyOtherVisual = (tid: string) =>
    comp.text_clips.some((c) => c.track_id === tid) ||
    comp.graphic_clips.some((c) => c.track_id === tid) ||
    comp.quiz_clips.some((c) => c.track_id === tid);

  const visualTrack = comp.tracks.find((t) => !t.locked && hasVisualOnTrack(t.track_id));
  if (visualTrack) return visualTrack.track_id;

  const emptyNonAudio = comp.tracks.find(
    (t) =>
      !t.locked &&
      !hasAudioOnTrack(t.track_id) &&
      !hasAnyOtherVisual(t.track_id) &&
      !/audio|voix|voice|musique/i.test(t.name),
  );
  if (emptyNonAudio) return emptyNonAudio.track_id;

  const nonAudioOnly = comp.tracks.find((t) => !t.locked && !hasAudioOnTrack(t.track_id));
  if (nonAudioOnly) return nonAudioOnly.track_id;

  const unlocked = comp.tracks.find((t) => !t.locked);
  return unlocked?.track_id ?? comp.tracks[0]?.track_id ?? '';
}

export function findVoiceTrackAndClips(comp: ExtendedComposition | null): {
  track: CompositionTrack | null;
  clips: Array<{ clipId: string; startUs: number; durationUs: number; path: string | null; label: string }>;
} {
  if (!comp) return { track: null, clips: [] };
  const disabled = new Set(comp.disabled_clip_ids ?? []);
  const activeAudio = comp.audio_clips.filter((c) => !disabled.has(c.clip_id));
  const preferredClip =
    activeAudio.find((c) => String(c.kind).toLowerCase() === 'voiceover') ?? activeAudio[0];
  if (!preferredClip) {
    const namedTrack = comp.tracks.find((t) => /voice|voix/i.test(t.name)) ?? null;
    return { track: namedTrack, clips: [] };
  }
  const track = comp.tracks.find((t) => t.track_id === preferredClip.track_id) ?? null;
  const clips = activeAudio
    .filter((c) => c.track_id === preferredClip.track_id)
    .map((c) => {
      const asset = comp.assets.find((a) => a.asset_id === c.asset_id);
      return {
        clipId: c.clip_id,
        startUs: c.start_us,
        durationUs: c.duration_us,
        path: asset?.path ?? null,
        label: asset?.name || c.narration_text || 'Voix',
      };
    });
  return { track, clips };
}

export function readStoredVisualsTimelineHeight(): number {
  try {
    const raw = localStorage.getItem(STORAGE_HEIGHT_KEY);
    if (!raw) return DEFAULT_HEIGHT_PX;
    const parsed = Number(raw);
    if (!Number.isFinite(parsed)) return DEFAULT_HEIGHT_PX;
    return Math.max(190, Math.min(620, Math.round(parsed)));
  } catch {
    return DEFAULT_HEIGHT_PX;
  }
}

export function persistVisualsTimelineHeight(px: number): void {
  try {
    const clamped = Math.max(190, Math.min(620, Math.round(px)));
    localStorage.setItem(STORAGE_HEIGHT_KEY, String(clamped));
  } catch {
    // ignore storage errors
  }
}
