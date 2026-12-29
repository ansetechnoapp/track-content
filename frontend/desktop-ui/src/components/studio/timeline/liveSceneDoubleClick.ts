import { app } from '../../../lib/state.svelte';
import { studio, type ExtendedComposition, type UnifiedClipRef } from '../../../lib/studio.svelte';
import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
import { isMotionCraftHaystack, motionCraftLive } from '../../../lib/studio/motionCraftLive.svelte';
import type { CanvasHitTarget } from './timelineCanvasTypes';

const DOUBLE_CLICK_MS = 340;

function isLiveSceneClip(comp: ExtendedComposition, clip: UnifiedClipRef): boolean {
  if (clip.kind !== 'video') return false;
  if (motionCraftLive.isKnownLiveSceneClip(clip.clipId)) return true;
  const v = comp.video_clips.find((c) => c.clip_id === clip.clipId);
  const asset = v ? comp.assets.find((a) => a.asset_id === v.asset_id) : null;
  const sourcePath = (asset as { source_path?: string | null } | null)?.source_path ?? '';
  return isMotionCraftHaystack(`${asset?.path ?? ''} ${sourcePath} ${asset?.name ?? ''} ${clip.label}`);
}

/** Double-clic sur un clip LiveScene : ouvre le Focus Scène in-place dans Montage vidéo (Option C+). */
export function createLiveSceneDoubleClick() {
  let lastClipId = '';
  let lastAtMs = 0;
  return {
    reset(): void {
      lastClipId = '';
    },
    /** Retourne `true` quand le clic a ouvert la sous-timeline et ne doit pas démarrer un glisser. */
    handle(comp: ExtendedComposition, clip: UnifiedClipRef, kind: CanvasHitTarget['kind']): boolean {
      const now = Date.now();
      if (
        kind !== 'trim_left' &&
        kind !== 'trim_right' &&
        lastClipId === clip.clipId &&
        now - lastAtMs < DOUBLE_CLICK_MS &&
        isLiveSceneClip(comp, clip)
      ) {
        lastClipId = '';
        lastAtMs = 0;
        if (studio.playheadUs < clip.startUs || studio.playheadUs >= clip.startUs + clip.durationUs) {
          studio.seek(clip.startUs);
        }
        if (app.studioView === 'montage_video') {
          motionCraftLive.openInPlaceLiveScene(clip.clipId);
        } else {
          motionWorkspace.openLiveScene(clip.clipId);
        }
        return true;
      }
      lastClipId = clip.clipId;
      lastAtMs = now;
      return false;
    },
  };
}
