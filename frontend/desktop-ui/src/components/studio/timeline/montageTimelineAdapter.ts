import { bridge } from '../../../lib/ipc';
import type { ExtendedComposition, UnifiedClipRef } from '../../../lib/studio.svelte';
import { motionCraftLive } from '../../../lib/studio/motionCraftLive.svelte';
import { clipKeyframeDots, clipVisualBadges } from './timelineMediaVisuals';
import type {
  CanvasTimelineClip,
  CanvasTimelineClipKind,
  CanvasTimelineMarker,
  CanvasTimelineTrack,
} from './timelineCanvasTypes';

export const MONTAGE_TRACK_HEIGHT_PX = 36;

export interface MontageExternalDropGhost {
  trackId: string;
  startUs: number;
  durationUs: number;
  label: string;
}

export interface MontageCanvasProjectionInput {
  comp: ExtendedComposition;
  allClips: UnifiedClipRef[];
  hiddenTrackIds: Set<string>;
  selectedClipIds: string[];
  disabledSet: Set<string>;
  mutedSourceSet: Set<string>;
  linkedClipIds: Set<string>;
  fps: number;
  rowHeightPx?: number;
  audioWaveforms: Record<string, number[]>;
  videoThumbs: Record<string, string>;
  displayedWorkArea: { inUs: number | null; outUs: number | null };
  shareSelectionEnabled: boolean;
  shareRangeDrag: { startUs: number; currentUs: number } | null;
  shareTargets: Array<
    | { kind: 'clip'; clipId: string }
    | { kind: 'range'; startUs: number; endUs: number; trackIds?: string[] | null }
  >;
  externalDropGhost?: MontageExternalDropGhost | null;
  fadeOverrides?: Record<string, { inUs: number; outUs: number }>;
  workAreaIncludesTrack: (trackId: string) => boolean;
  effectiveTrackForClip: (clip: UnifiedClipRef) => string;
  effectiveBoundsForClip: (clip: UnifiedClipRef) => { startUs: number; durationUs: number; dragging: boolean };
  clipAssetPath: (clip: UnifiedClipRef) => string | null;
}

function clipKindOf(kind: string): CanvasTimelineClipKind {
  if (kind === 'audio' || kind === 'image' || kind === 'text' || kind === 'video') return kind;
  if (kind === 'graphic' || kind === 'quiz') return 'template';
  return 'video';
}

function colorTokenForClipKind(kind: string): string {
  if (kind === 'audio') return '--track-audio';
  if (kind === 'text') return '--track-text';
  if (kind === 'graphic' || kind === 'quiz') return '--track-template';
  return '--track-video';
}

export function projectMontageToCanvasTracks(input: MontageCanvasProjectionInput): CanvasTimelineTrack[] {
  const {
    comp, allClips, hiddenTrackIds, selectedClipIds, disabledSet, mutedSourceSet, linkedClipIds,
    fps, rowHeightPx = MONTAGE_TRACK_HEIGHT_PX, audioWaveforms, videoThumbs, displayedWorkArea,
    shareSelectionEnabled, shareRangeDrag, shareTargets, externalDropGhost = null,
    fadeOverrides = {}, workAreaIncludesTrack, effectiveTrackForClip, effectiveBoundsForClip, clipAssetPath,
  } = input;

  const selectedShareClipIds = new Set(
    shareTargets.filter((t): t is { kind: 'clip'; clipId: string } => t.kind === 'clip').map((t) => t.clipId),
  );
  const audioClipById = new Map(comp.audio_clips.map((ac) => [ac.clip_id, ac]));
  const videoClipById = new Map(comp.video_clips.map((vc) => [vc.clip_id, vc]));
  const transitionInByClip = new Map<string, string>();
  const transitionOutByClip = new Map<string, string>();
  for (const tr of comp.clip_transitions ?? []) {
    transitionOutByClip.set(tr.from_clip_id, tr.kind);
    transitionInByClip.set(tr.to_clip_id, tr.kind);
  }
  const groupNumberByClip = new Map<string, number>();
  (comp.linked_clip_groups ?? []).forEach((grp, idx) => {
    for (const id of grp) groupNumberByClip.set(id, idx + 1);
  });

  const tracks: CanvasTimelineTrack[] = [];
  for (const track of comp.tracks) {
    if (hiddenTrackIds.has(track.track_id)) continue;

    const markers: CanvasTimelineMarker[] = [];
    if (
      displayedWorkArea.inUs !== null &&
      displayedWorkArea.outUs !== null &&
      displayedWorkArea.outUs > displayedWorkArea.inUs &&
      workAreaIncludesTrack(track.track_id)
    ) {
      markers.push({
        id: `work-${track.track_id}`,
        kind: 'work_area',
        startUs: displayedWorkArea.inUs,
        endUs: displayedWorkArea.outUs,
        colorToken: '--track-text',
      });
    }
    if (shareSelectionEnabled) {
      shareTargets.forEach((target, sIdx) => {
        if (target.kind === 'range' && (!target.trackIds || target.trackIds.includes(track.track_id))) {
          markers.push({
            id: `share-${track.track_id}-${sIdx}`,
            kind: 'share_range',
            startUs: target.startUs,
            endUs: target.endUs,
            label: String.fromCharCode(65 + sIdx),
            colorToken: '--accent',
          });
        }
      });
      if (shareRangeDrag) {
        const a = Math.min(shareRangeDrag.startUs, shareRangeDrag.currentUs);
        const b = Math.max(shareRangeDrag.startUs, shareRangeDrag.currentUs);
        if (b > a) {
          markers.push({ id: `share-drag-${track.track_id}`, kind: 'share_range', startUs: a, endUs: b, colorToken: '--accent' });
        }
      }
    }

    const clips: CanvasTimelineClip[] = [];
    for (const clip of allClips) {
      if (effectiveTrackForClip(clip) !== track.track_id) continue;
      const bounds = effectiveBoundsForClip(clip);
      const badges = clipVisualBadges(comp, clip);
      const kfDots = clipKeyframeDots(comp, clip, fps);
      const assetPath = clipAssetPath(clip);
      const assetObj = clip.assetId ? comp.assets.find((a) => a.asset_id === clip.assetId) : undefined;
      const audioClip = clip.kind === 'audio' ? audioClipById.get(clip.clipId) : undefined;
      const videoClip = clip.kind === 'video' ? videoClipById.get(clip.clipId) : undefined;
      const fadeOverride = fadeOverrides[clip.clipId];
      const thumbUrl =
        clip.kind === 'image' && assetPath
          ? bridge.mediaUrl(assetPath, assetObj?.sha256 ? assetObj.sha256.slice(0, 12) : comp.revision)
          : clip.kind === 'video' && assetPath
            ? videoThumbs[assetPath]
            : undefined;
      const isLiveScene =
        clip.kind === 'video' &&
        (motionCraftLive.isKnownLiveSceneClip(clip.clipId) ||
          Boolean(
            (comp as ExtendedComposition & { motion_craft_recipes?: Record<string, unknown> })
              .motion_craft_recipes?.[clip.clipId],
          ));
      const groupNum = groupNumberByClip.get(clip.clipId);
      const badgeParts: string[] = [];
      if (isLiveScene) badgeParts.push('◈ Scène');
      if (groupNum !== undefined) badgeParts.push(`G${groupNum}`);
      if (badges.isCandidate) badgeParts.push('À VALIDER');
      if (badges.fxCount > 0) badgeParts.push(`FX·${badges.fxCount}`);
      if (badges.varCount > 0) badgeParts.push(`VAR·${badges.varCount}`);
      if (badges.playbackRate !== null) badgeParts.push(`${badges.playbackRate.toFixed(1)}×`);
      const prefix = `${linkedClipIds.has(clip.clipId) ? '⫘ ' : ''}${mutedSourceSet.has(clip.clipId) ? '🔇 ' : ''}`;

      clips.push({
        id: clip.clipId,
        trackId: track.track_id,
        kind: clipKindOf(clip.kind),
        startUs: Math.max(0, bounds.startUs),
        durationUs: Math.max(1, bounds.durationUs),
        label: `${prefix}${clip.label}`,
        badge: badgeParts.length > 0 ? badgeParts.join(' · ') : undefined,
        colorToken: colorTokenForClipKind(clip.kind),
        selected: selectedClipIds.includes(clip.clipId) || selectedShareClipIds.has(clip.clipId),
        locked: track.locked,
        muted: track.muted,
        disabled: disabledSet.has(clip.clipId),
        candidate: badges.isCandidate,
        waveformPeaks: clip.kind === 'audio' && assetPath ? audioWaveforms[assetPath] : undefined,
        sourceInUs: audioClip?.source_in_us ?? videoClip?.source_in_us ?? 0,
        assetDurationUs: assetObj?.duration_us ?? 0,
        waveformGain: audioClip?.gain ?? 1,
        fades: audioClip
          ? (fadeOverride ?? { inUs: audioClip.fade_in_us, outUs: audioClip.fade_out_us })
          : undefined,
        transitionInLabel: transitionInByClip.get(clip.clipId) ?? null,
        transitionOutLabel: transitionOutByClip.get(clip.clipId) ?? null,
        playbackRate: badges.playbackRate,
        thumbUrl,
        keyframes: kfDots.length > 0 ? kfDots.map((d) => ({ id: String(d.frame), timeUs: d.absUs, label: d.properties.join(', ') })) : undefined,
      });
    }

    if (externalDropGhost && externalDropGhost.trackId === track.track_id) {
      clips.push({
        id: '__external_drop_ghost__',
        trackId: track.track_id,
        kind: 'video',
        startUs: Math.max(0, externalDropGhost.startUs),
        durationUs: Math.max(200_000, externalDropGhost.durationUs),
        label: externalDropGhost.label,
        colorToken: '--accent',
        ghost: true,
      });
    }

    tracks.push({
      id: track.track_id,
      label: track.name,
      kind: 'video',
      heightPx: rowHeightPx,
      locked: track.locked,
      muted: track.muted,
      hidden: !track.visible,
      clips,
      markers: markers.length > 0 ? markers : undefined,
    });
  }

  return tracks;
}
