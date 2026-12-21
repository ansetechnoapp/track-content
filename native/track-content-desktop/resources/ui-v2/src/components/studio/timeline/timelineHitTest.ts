import type {
  CanvasHitTarget,
  CanvasSelectionRect,
  CanvasTimelineClip,
  CanvasTimelineTrack,
} from './timelineCanvasTypes';

const TRIM_HANDLE_PX = 6;
const FADE_HANDLE_PX = 8;
const POINT_HIT_RADIUS_PX = 6;

export interface HitTestParams {
  xPx: number;
  yPx: number;
  scrollLeftPx: number;
  scrollTopPx: number;
  pixelsPerSecond: number;
  tracks: CanvasTimelineTrack[];
}

export function usToX(timeUs: number, pixelsPerSecond: number): number {
  return (timeUs / 1_000_000) * pixelsPerSecond;
}

export function xToUs(xPx: number, pixelsPerSecond: number): number {
  if (pixelsPerSecond <= 0) return 0;
  return Math.max(0, Math.round((xPx / pixelsPerSecond) * 1_000_000));
}

export function computeTrackTopPx(tracks: CanvasTimelineTrack[], trackIndex: number): number {
  let y = 0;
  for (let i = 0; i < trackIndex && i < tracks.length; i += 1) {
    y += tracks[i].heightPx;
  }
  return y;
}

export function findTrackAtY(
  tracks: CanvasTimelineTrack[],
  contentY: number,
): { track: CanvasTimelineTrack; index: number; topPx: number } | null {
  let y = 0;
  for (let i = 0; i < tracks.length; i += 1) {
    const track = tracks[i];
    if (contentY >= y && contentY < y + track.heightPx) {
      return { track, index: i, topPx: y };
    }
    y += track.heightPx;
  }
  return null;
}

export function hitTestTimelineCanvas(params: HitTestParams): CanvasHitTarget | null {
  const contentX = params.xPx + params.scrollLeftPx;
  const contentY = params.yPx + params.scrollTopPx;
  const timeUs = xToUs(contentX, params.pixelsPerSecond);
  const found = findTrackAtY(params.tracks, contentY);
  if (!found) return null;

  const { track, index, topPx } = found;
  const localY = contentY - topPx;
  const clipTop = 4;
  const clipBottom = track.heightPx - 4;

  // Check clips from top-most (last rendered) to bottom-most.
  for (let i = track.clips.length - 1; i >= 0; i -= 1) {
    const clip = track.clips[i];
    const startX = usToX(clip.startUs, params.pixelsPerSecond);
    const width = Math.max(2, usToX(clip.durationUs, params.pixelsPerSecond));
    const endX = startX + width;

    if (contentX < startX - TRIM_HANDLE_PX || contentX > endX + TRIM_HANDLE_PX) continue;
    if (localY < clipTop || localY > clipBottom) continue;

    // 1. Trim handles
    if (Math.abs(contentX - startX) <= TRIM_HANDLE_PX) {
      return { kind: 'trim_left', trackId: track.id, trackIndex: index, clipId: clip.id, timeUs };
    }
    if (Math.abs(contentX - endX) <= TRIM_HANDLE_PX) {
      return { kind: 'trim_right', trackId: track.id, trackIndex: index, clipId: clip.id, timeUs };
    }

    // 2. Fade handles (top corners)
    if (clip.fades && localY <= clipTop + 14) {
      const fadeInX = startX + usToX(clip.fades.inUs, params.pixelsPerSecond);
      const fadeOutX = endX - usToX(clip.fades.outUs, params.pixelsPerSecond);
      if (Math.abs(contentX - fadeInX) <= FADE_HANDLE_PX) {
        return { kind: 'fade_in', trackId: track.id, trackIndex: index, clipId: clip.id, timeUs };
      }
      if (Math.abs(contentX - fadeOutX) <= FADE_HANDLE_PX) {
        return { kind: 'fade_out', trackId: track.id, trackIndex: index, clipId: clip.id, timeUs };
      }
    }

    // 3. Keyframe diamonds / envelope points
    if (clip.envelopePoints) {
      const height = Math.max(1, clipBottom - clipTop);
      for (const pt of clip.envelopePoints) {
        const px = usToX(pt.timeUs, params.pixelsPerSecond);
        const py = clipBottom - Math.max(0, Math.min(1, pt.value)) * height;
        if (Math.hypot(contentX - px, localY - py) <= POINT_HIT_RADIUS_PX) {
          return {
            kind: 'envelope_point',
            trackId: track.id,
            trackIndex: index,
            clipId: clip.id,
            pointId: pt.id,
            timeUs,
          };
        }
      }
    }

    if (clip.keyframes) {
      const kfY = clipTop + 10;
      for (const kf of clip.keyframes) {
        const kx = usToX(kf.timeUs, params.pixelsPerSecond);
        if (Math.hypot(contentX - kx, localY - kfY) <= POINT_HIT_RADIUS_PX) {
          return {
            kind: 'keyframe',
            trackId: track.id,
            trackIndex: index,
            clipId: clip.id,
            pointId: kf.id,
            timeUs,
          };
        }
      }
    }

    // 4. Clip body
    return { kind: 'clip_body', trackId: track.id, trackIndex: index, clipId: clip.id, timeUs };
  }

  // 5. Markers on the track
  if (track.markers) {
    for (const marker of track.markers) {
      const mx = usToX(marker.startUs, params.pixelsPerSecond);
      const endX = marker.endUs ? usToX(marker.endUs, params.pixelsPerSecond) : mx + 6;
      if (contentX >= mx - 3 && contentX <= endX + 3) {
        return {
          kind: 'marker',
          trackId: track.id,
          trackIndex: index,
          markerId: marker.id,
          timeUs,
        };
      }
    }
  }

  return { kind: 'empty_track', trackId: track.id, trackIndex: index, timeUs };
}

export function computeHoverCursor(target: CanvasHitTarget | null): string {
  if (!target) return 'default';
  switch (target.kind) {
    case 'trim_left':
    case 'trim_right':
    case 'fade_in':
    case 'fade_out':
      return 'ew-resize';
    case 'keyframe':
    case 'envelope_point':
      return 'pointer';
    case 'clip_body':
      return 'grab';
    case 'marker':
      return 'pointer';
    case 'empty_track':
    default:
      return 'default';
  }
}

export function selectClipsInRect(
  tracks: CanvasTimelineTrack[],
  rect: CanvasSelectionRect,
  pixelsPerSecond: number,
  scrollLeftPx: number,
  scrollTopPx: number,
): CanvasTimelineClip[] {
  const minX = Math.min(rect.x0, rect.x1) + scrollLeftPx;
  const maxX = Math.max(rect.x0, rect.x1) + scrollLeftPx;
  const minY = Math.min(rect.y0, rect.y1) + scrollTopPx;
  const maxY = Math.max(rect.y0, rect.y1) + scrollTopPx;

  const selected: CanvasTimelineClip[] = [];
  let y = 0;
  for (const track of tracks) {
    const trackTop = y;
    const trackBottom = y + track.heightPx;
    y = trackBottom;
    if (trackBottom < minY || trackTop > maxY) continue;
    for (const clip of track.clips) {
      const startX = usToX(clip.startUs, pixelsPerSecond);
      const endX = startX + Math.max(2, usToX(clip.durationUs, pixelsPerSecond));
      if (endX >= minX && startX <= maxX) {
        selected.push(clip);
      }
    }
  }
  return selected;
}
