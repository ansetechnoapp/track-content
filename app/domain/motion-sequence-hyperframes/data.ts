import type { MotionSequenceHyperFramesEntry } from "./types.ts";

export const DEFAULT_MOTION_SEQUENCE_ENTRIES: MotionSequenceHyperFramesEntry[] = [
  {
    sequence: {
      key: "intro",
      title: "Intro titre",
      family: "Intros",
      description: "Faire apparaître un titre fort.",
    },
    values: {},
    durationSeconds: 3,
  },
];

export function resolveMotionSequenceEntries(
  entries: MotionSequenceHyperFramesEntry[],
): MotionSequenceHyperFramesEntry[] {
  return entries.length > 0 ? entries : DEFAULT_MOTION_SEQUENCE_ENTRIES;
}
