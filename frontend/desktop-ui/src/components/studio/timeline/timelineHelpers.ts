import type { UnifiedClipRef } from '../../../lib/studio.svelte';
import type { Composition, CompositionTrack } from '../../../lib/types';
import { studioX5 } from '../../../lib/studio/studioX5.svelte';

/** Plafond aligné sur `MAX_COMPOSITION_TRACKS` dans `composition.rs`. */
export const MAX_COMPOSITION_TRACKS = 512;

/** Nom de la prochaine piste créée par `Composition::add_track()`. */
export function nextDefaultTrackName(tracks: CompositionTrack[]): string {
  const existing = new Set(tracks.map((t) => t.name));
  let num = 1;
  while (existing.has(`Piste ${num}`)) {
    num += 1;
  }
  return `Piste ${num}`;
}

export type CtxMenuState =
  | { kind: 'chrono'; x: number; y: number; compositionId: string; index: number }
  | { kind: 'track'; x: number; y: number; trackId: string; index: number }
  | { kind: 'clip'; x: number; y: number; clip: UnifiedClipRef; timeUs: number }
  | { kind: 'ruler'; x: number; y: number; timeUs: number; markerId: string | null }
  | null;

export type RenameModalState =
  | { kind: 'chrono'; id: string; draft: string; currentName: string }
  | { kind: 'track'; id: string; draft: string; currentName: string }
  | null;

export function readStoredTimelineHeight(): number {
  if (typeof window === 'undefined') return 238;
  const parsed = Number(window.localStorage.getItem('tc_ui_v2_timeline_height'));
  return Number.isFinite(parsed) && parsed >= 180 ? Math.min(620, parsed) : 238;
}

export function persistTimelineHeight(value: number): void {
  try {
    window.localStorage.setItem('tc_ui_v2_timeline_height', String(Math.round(value)));
  } catch {
    // stockage local indisponible : la hauteur reste locale à la session
  }
}

/** Libellés de règle au format MM:SS.mmm, quelle que soit l'échelle. */
export function formatRulerLabel(seconds: number): string {
  const totalMs = Math.round(seconds * 1000);
  const mins = Math.floor(totalMs / 60_000);
  const secs = Math.floor((totalMs % 60_000) / 1000);
  const ms = totalMs % 1000;
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}.${String(ms).padStart(3, '0')}`;
}

/** Libellé flottant de la pilule de glissement (`paint_drag_delta_badge`). */
export function formatDeltaSeconds(us: number): string {
  const seconds = us / 1_000_000;
  return `${seconds >= 0 ? '+' : ''}${seconds.toFixed(3)}`;
}

export function formatHudTs(us: number | null): string {
  if (us === null) return '—';
  const sec = Math.max(0, us) / 1_000_000;
  const mins = Math.floor(sec / 60);
  const rem = (sec % 60).toFixed(3).padStart(6, '0');
  return `${String(mins).padStart(2, '0')}:${rem}`;
}

/** Aligne sur la frontière d'image (miroir de `align_to_frame`). */
export function alignToFrame(us: number, fps: number): number {
  const frameUs = 1_000_000 / Math.max(1, fps);
  return Math.max(0, Math.round(Math.round(us / frameUs) * frameUs));
}

export function clipOverlapsRange(
  clip: UnifiedClipRef,
  startUs: number,
  endUs: number,
  scope: string[] | null,
): boolean {
  if (scope && !scope.includes(clip.trackId)) return false;
  return clip.startUs < endUs && clip.startUs + clip.durationUs > startUs;
}

/** `track_controls.rs::applicable_state_controls` : œil/haut-parleur selon le contenu de la piste. */
export function trackControlsVisibility(
  comp: Composition | null,
  track: CompositionTrack,
): { showEye: boolean; showSpeaker: boolean } {
  if (!comp) return { showEye: true, showSpeaker: true };
  const tid = track.track_id;
  const hasVideo = comp.video_clips.some((c) => c.track_id === tid);
  const hasAudio = comp.audio_clips.some((c) => c.track_id === tid);
  const hasSilentVisual =
    comp.text_clips.some((c) => c.track_id === tid) ||
    comp.graphic_clips.some((c) => c.track_id === tid) ||
    comp.image_clips.some((c) => c.track_id === tid) ||
    comp.quiz_clips.some((c) => c.track_id === tid);
  if (hasVideo || !(hasAudio || hasSilentVisual)) {
    return { showEye: true, showSpeaker: true };
  }
  return { showEye: hasSilentVisual, showSpeaker: hasAudio };
}

export function openMenuPosition(x: number, y: number): { left: number; top: number } {
  const maxW = typeof window !== 'undefined' ? Math.max(8, window.innerWidth - 16) : 880;
  const maxH = typeof window !== 'undefined' ? Math.max(8, window.innerHeight - 16) : 440;
  return {
    left: Math.max(8, Math.min(x, maxW)),
    top: Math.max(8, Math.min(y, maxH)),
  };
}

export function computeMajorStepSec(frameStepSec: number, pxPerSec: number): number {
  const candidates = [
    frameStepSec,
    frameStepSec * 2,
    frameStepSec * 5,
    0.1,
    0.25,
    0.5,
    1,
    2,
    5,
    10,
    15,
    30,
    60,
    120,
  ];
  for (const step of candidates) {
    if (step * pxPerSec >= 68) return step;
  }
  return 300;
}

export function buildRulerTicks(
  totalSecs: number,
  majorStepSec: number,
  minorStepSec: number,
  visibleStartPx = 0,
  visibleWidthPx = 0,
  pxPerSec = 48,
): Array<{ sec: number; label: string; major: boolean }> {
  const ticks: Array<{ sec: number; label: string; major: boolean }> = [];
  const safeMinor = Math.max(0.01, minorStepSec);
  const safeMajor = Math.max(safeMinor, majorStepSec);
  const dense = visibleWidthPx <= 0 && totalSecs / safeMinor > 1500;
  const step = dense ? safeMajor : safeMinor;
  const maxIndex = Math.floor(totalSecs / step);

  let firstIdx = 0;
  let lastIdx = maxIndex;
  if (visibleWidthPx > 0 && pxPerSec > 0) {
    const overscanPx = 240;
    const startSec = Math.max(0, (visibleStartPx - overscanPx) / pxPerSec);
    const endSec = Math.min(totalSecs, (visibleStartPx + visibleWidthPx + overscanPx) / pxPerSec);
    firstIdx = Math.max(0, Math.floor(startSec / step));
    lastIdx = Math.min(maxIndex, Math.ceil(endSec / step));
  }

  for (let i = firstIdx; i <= lastIdx; i += 1) {
    const major = dense || i % 5 === 0;
    const sec = i * step;
    ticks.push({ sec, label: major ? formatRulerLabel(sec) : '', major });
  }
  return ticks;
}

export function snapTimelineUs(
  rawUs: number,
  fps: number,
  autoSnap: boolean,
  pxPerSec: number,
  playheadUs: number,
  markers: Array<{ time_us: number }>,
  allClips: Array<{ clipId: string; startUs: number; durationUs: number }>,
  ignoreClipId?: string,
): number {
  const target = alignToFrame(Math.max(0, rawUs), fps);
  if (!autoSnap) return target;
  const thresholdUs = (8 / pxPerSec) * 1_000_000;
  let nearest = target;
  let nearestDistance = thresholdUs + 1;
  const consider = (candidate: number) => {
    const distance = Math.abs(candidate - target);
    if (distance < nearestDistance) {
      nearest = candidate;
      nearestDistance = distance;
    }
  };
  consider(0);
  consider(playheadUs);
  for (const marker of markers) consider(marker.time_us);
  for (const clip of allClips) {
    if (clip.clipId === ignoreClipId) continue;
    consider(clip.startUs);
    consider(clip.startUs + clip.durationUs);
  }
  return alignToFrame(nearest, fps);
}

export function sourceLimitForClip(
  clipId: string,
  allClips: Array<{ clipId: string; assetId?: string | null }>,
  assets: Array<{ asset_id: string; duration_us: number }>,
): number | null {
  const clip = allClips.find((c) => c.clipId === clipId);
  if (!clip?.assetId) return null;
  const asset = assets.find((a) => a.asset_id === clip.assetId);
  return asset && asset.duration_us > 0 ? asset.duration_us : null;
}

export function hasClipCollision(
  trackId: string,
  startUs: number,
  durationUs: number,
  ignoreClipId: string,
  allClips: Array<{ clipId: string; trackId: string; startUs: number; durationUs: number }>,
): boolean {
  const endUs = startUs + durationUs;
  return allClips.some(
    (c) =>
      c.clipId !== ignoreClipId &&
      c.trackId === trackId &&
      c.startUs < endUs &&
      c.startUs + c.durationUs > startUs,
  );
}

export function findLaneHitAt(
  lanesInnerEl: HTMLElement | null,
  clientY: number,
): { trackId: string | null; belowLast: boolean } {
  if (!lanesInnerEl) return { trackId: null, belowLast: false };
  const lanes = lanesInnerEl.querySelectorAll<HTMLElement>('.tl-lane[data-track-id]');
  let lastBottom = 0;
  for (const lane of lanes) {
    const rect = lane.getBoundingClientRect();
    lastBottom = Math.max(lastBottom, rect.bottom);
    if (clientY >= rect.top && clientY <= rect.bottom) {
      return { trackId: lane.dataset.trackId ?? null, belowLast: false };
    }
  }
  return { trackId: null, belowLast: lanes.length > 0 && clientY > lastBottom };
}

export function handleTimelineLaneDrop(
  event: DragEvent,
  dropUs: number,
  trackId: string | undefined,
  actions: {
    toggleEffectOnClip: (eff: string) => Promise<void>;
    addTextPreset: (preset: string, startUs?: number, trackId?: string, createTrackOnDrop?: boolean) => Promise<void>;
    applyTemplate: (templateId: string, opts?: { startUs?: number; transparentBackground?: boolean }) => Promise<void>;
    applyTemplateBrick: (templateId: string, trackName: string, startUs?: number, targetTrackId?: string, createTrackOnDrop?: boolean) => Promise<void>;
    insertMediaAsset: (opts: { assetId?: string; sourcePath?: string; kind?: string; startUs?: number; trackId?: string; createTrackOnDrop?: boolean }) => Promise<void>;
  },
): void {
  const trSlug = event.dataTransfer?.getData('application/x-tc-transition');
  if (trSlug) {
    void studioX5.setTransition(trSlug);
    return;
  }
  const lutSlug = event.dataTransfer?.getData('application/x-tc-grade');
  if (lutSlug) {
    void studioX5.applyGrade({ lut_preset: lutSlug, intensity: 1 });
    return;
  }
  const eff = event.dataTransfer?.getData('application/x-tc-effect');
  if (eff) {
    void actions.toggleEffectOnClip(eff);
    return;
  }
  const preset = event.dataTransfer?.getData('application/x-tc-text-preset');
  if (preset) {
    void actions.addTextPreset(preset, dropUs, trackId);
    return;
  }
  const rawTemplate = event.dataTransfer?.getData('application/x-tc-template');
  if (rawTemplate) {
    try {
      const parsed = JSON.parse(rawTemplate) as { templateId: string; transparentBackground?: boolean };
      void actions.applyTemplate(parsed.templateId, {
        startUs: dropUs,
        transparentBackground: parsed.transparentBackground,
      });
    } catch {
      // ignore
    }
    return;
  }
  const rawBrick = event.dataTransfer?.getData('application/x-tc-brick');
  if (rawBrick && trackId) {
    try {
      const parsed = JSON.parse(rawBrick) as { templateId: string; trackName: string };
      void actions.applyTemplateBrick(parsed.templateId, parsed.trackName, dropUs, trackId);
    } catch {
      // ignore
    }
    return;
  }
  const rawMedia = event.dataTransfer?.getData('application/x-tc-media');
  if (rawMedia) {
    try {
      const parsed = JSON.parse(rawMedia) as { assetId?: string; sourcePath?: string; kind?: string };
      void actions.insertMediaAsset({ ...parsed, startUs: dropUs, trackId });
    } catch {
      // ignore
    }
  }
}

/** Largeur d'en-tête gauche unifiée (parité editing_studio_timeline_chassis.rs). */
export function computeTimelineHeadWidth(containerWidth: number): number {
  return containerWidth >= 1180 ? 220 : 172;
}
