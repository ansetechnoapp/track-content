import type { MotionSequenceHyperFramesProps } from "./types.ts";
import { resolveMotionSequenceEntries } from "./data.ts";

export const motionSequenceEntryFrames = (durationSeconds: number, fps: number): number =>
  Math.max(1, Math.round(Math.max(1.5, Math.min(8, durationSeconds)) * fps));

export function buildMotionSequenceSchedule(props: MotionSequenceHyperFramesProps) {
  let startFrame = 0;
  return resolveMotionSequenceEntries(props.entries).map((entry) => {
    const frames = motionSequenceEntryFrames(entry.durationSeconds, props.fps);
    const item = { ...entry, startFrame, frames, start: startFrame / props.fps, duration: frames / props.fps };
    startFrame += frames;
    return item;
  });
}

export function motionSequenceDuration(props: MotionSequenceHyperFramesProps): number {
  return buildMotionSequenceSchedule(props).reduce((duration, entry) => duration + entry.duration, 0);
}
