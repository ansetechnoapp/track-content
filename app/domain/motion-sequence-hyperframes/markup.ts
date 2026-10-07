import type { MotionSequenceHyperFramesProps } from "./types.ts";

function escapeAttribute(value: string): string {
  return value.replace(/[&"<>]/gu, (character) => ({ "&": "&amp;", '"': "&quot;", "<": "&lt;", ">": "&gt;" })[character] || character);
}

export function buildMotionSequenceMarkup(props: MotionSequenceHyperFramesProps): string {
  const media = `${props.houseVideoUrl ? `<video id="sequence-video" src="${escapeAttribute(props.houseVideoUrl)}" muted playsinline preload="auto"></video>` : ""}${props.audioUrl ? `<audio id="sequence-audio" src="${escapeAttribute(props.audioUrl)}" preload="auto"></audio>` : ""}`;
  return `<main id="motion-sequence-root" class="motion-sequence-frame w-full h-full"><canvas id="sequence-canvas" class="w-full h-full" width="${props.width}" height="${props.height}" aria-label="Aperçu de la séquence Motion"></canvas>${media}</main>`;
}
