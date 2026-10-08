import type { MotionSequenceHyperFramesProps } from "./types.ts";
import { buildMotionSequenceSchedule, motionSequenceDuration } from "./timing.ts";

function escapeAttribute(value: string): string {
  return value.replace(/[&"<>]/gu, (character) => ({ "&": "&amp;", '"': "&quot;", "<": "&lt;", ">": "&gt;" })[character] || character);
}

export function buildMotionSequenceMarkup(props: MotionSequenceHyperFramesProps): string {
  const houseEntry = buildMotionSequenceSchedule(props).find((entry) => entry.sequence.key === "house-5s-pro");
  const video = props.houseVideoUrl && houseEntry
    ? `<video id="sequence-video" class="clip motion-sequence-video" src="${escapeAttribute(props.houseVideoUrl)}" muted playsinline preload="auto" data-start="${houseEntry.start}" data-duration="${houseEntry.duration}" data-track-index="0"></video>`
    : "";
  const duration = motionSequenceDuration(props);
  const audio = props.audioUrl
    ? `<audio id="sequence-audio" src="${escapeAttribute(props.audioUrl)}" preload="auto" data-start="0" data-duration="${duration}" data-track-index="2" data-volume="1"></audio>`
    : "";
  return `<main id="motion-sequence-root" class="motion-sequence-frame w-full h-full">${video}<canvas id="sequence-canvas" class="w-full h-full" width="${props.width}" height="${props.height}" aria-label="Aperçu de la séquence Motion"></canvas>${audio}</main>`;
}
