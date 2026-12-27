import { buildMotionSequenceAnimation } from "./animation.ts";
import { buildMotionSequenceMarkup } from "./markup.ts";
import { MOTION_SEQUENCE_HYPERFRAMES_CSS } from "./styles.ts";
import { motionSequenceDuration } from "./timing.ts";
import type { MotionSequenceHyperFramesProps } from "./types.ts";

function escapeAttribute(value: string): string {
  return value.replace(/[&"<>]/gu, (character) => ({ "&": "&amp;", '"': "&quot;", "<": "&lt;", ">": "&gt;" })[character] || character);
}

export function buildMotionSequenceHyperFramesComponent(props: MotionSequenceHyperFramesProps): string {
  const css = escapeAttribute(props.stylesheetHref);
  const gsap = escapeAttribute(props.gsapHref);
  const duration = motionSequenceDuration(props);
  return `<!doctype html><html lang="fr"><head><meta charset="UTF-8"><meta name="viewport" content="width=${props.width},height=${props.height}"><link rel="stylesheet" href="${css}"><script src="${gsap}"></script><style>${MOTION_SEQUENCE_HYPERFRAMES_CSS}</style></head><body><div id="root" data-composition-id="motion-sequence" data-start="0" data-width="${props.width}" data-height="${props.height}" data-duration="${duration}" data-fps="${props.fps}">${buildMotionSequenceMarkup(props)}</div><script>${buildMotionSequenceAnimation(props)}</script></body></html>`;
}

export type { MotionSequenceHyperFramesProps } from "./types";
