import type { MotionHyperFramesProps, MotionHyperFramesSlot } from "./types.ts";

const clamp = (value: number, minimum: number, maximum: number) => Math.min(maximum, Math.max(minimum, value));

function frameRate(props: MotionHyperFramesProps): number {
  return Math.max(1, props.fps || 30);
}

/** Keep duration rounding stable at the original integer-frame boundaries. */
export function motionHyperFramesDuration(props: MotionHyperFramesProps): number {
  return motionHyperFramesDurationFor(props.draft.durationSeconds, frameRate(props));
}

export function motionHyperFramesDurationFor(durationSeconds: number, fps = 30): number {
  const normalizedFps = Math.max(1, fps);
  const frameCount = Math.max(1, Math.round(Math.max(0, durationSeconds) * normalizedFps));
  return frameCount / normalizedFps;
}

function mediaUrl(mediaBaseUrl: string, mediaId: string): string {
  if (!mediaId || !mediaBaseUrl) return "";
  const url = new URL(mediaBaseUrl);
  url.pathname = `${url.pathname.replace(/\/$/u, "")}/${encodeURIComponent(mediaId)}`;
  return url.toString();
}

/** Pure, deterministic schedule builder for frame-derived scene windows. */
export function buildMotionHyperFramesSchedule(props: MotionHyperFramesProps): MotionHyperFramesSlot[] {
  const { draft, mediaBaseUrl } = props;
  const fps = frameRate(props);
  const supplied = draft.slots.filter((slot) => Boolean(slot.mediaId));
  const slots = draft.imageMode === "provided-images"
    ? (supplied.length ? supplied : draft.slots.slice(0, 1))
    : draft.slots;
  const frameCount = Math.max(1, Math.round(Math.max(0, draft.durationSeconds) * fps));
  const duration = frameCount / fps;
  const providedImages = draft.imageMode === "provided-images";
  const slotFrames = Math.max(1, Math.round(fps / 2));
  const sceneFrames = providedImages ? frameCount / Math.max(1, slots.length) : slotFrames;
  const visibleSlotCount = providedImages
    ? slots.length
    : Math.min(slots.length, Math.ceil(frameCount / slotFrames));
  const transitionFrames = Math.min(9, Math.max(1, Math.round(sceneFrames * 0.55)));
  const motionCycleDuration = sceneFrames / fps;

  return slots.slice(0, visibleSlotCount).map((slot, index) => {
    const startFrame = providedImages ? index * sceneFrames : index * slotFrames;
    const start = startFrame / fps;
    const remaining = duration - start;
    // Hold the final available slot until the composition ends.
    const sceneDuration = providedImages
      ? Math.min(sceneFrames / fps, remaining)
      : index === visibleSlotCount - 1 ? remaining : Math.min(slotFrames / fps, remaining);

    return {
      ...slot,
      mediaUrl: mediaUrl(mediaBaseUrl, slot.mediaId),
      start: clamp(start, 0, duration),
      duration: clamp(Math.min(sceneDuration, remaining), 0.001, duration),
      transitionDuration: transitionFrames / fps,
      motionCycleDuration,
    };
  });
}

export function motionHyperFramesDimensions(props: MotionHyperFramesProps): { width: number; height: number } {
  return { width: props.width, height: props.height };
}
