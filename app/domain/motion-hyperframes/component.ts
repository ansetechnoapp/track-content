import { buildMotionTemplateAnimation } from "./animation.ts";
import { buildMotionTemplateMarkup } from "./markup.ts";
import { MOTION_HYPERFRAMES_CSS } from "./styles.ts";
import { buildMotionHyperFramesSchedule, motionHyperFramesDuration } from "./timing.ts";
import type { MotionHyperFramesProps } from "./types.ts";

function escapeAttribute(value: string): string {
  return value.replace(/[&"<>]/gu, (character) => ({ "&": "&amp;", '"': "&quot;", "<": "&lt;", ">": "&gt;" })[character] || character);
}

/** A pure .ts HyperFrames component: typed props + HTML template + CSS + seekable GSAP. */
export function buildMotionHyperFramesComponent(props: MotionHyperFramesProps): string {
  const fps = props.fps || 30;
  const { width, height } = props;
  const duration = motionHyperFramesDuration(props);
  const body = buildMotionTemplateMarkup(props.template, props.draft, buildMotionHyperFramesSchedule(props), duration, props.mediaBaseUrl, fps);
  const cssHref = escapeAttribute(props.stylesheetHref);
  const gsapHref = escapeAttribute(props.gsapHref);
  const animation = buildMotionTemplateAnimation(props);
  const resolution = width >= height ? "landscape" : "portrait";
  return `<!doctype html>
<html lang="fr" data-resolution="${resolution}"><head><meta charset="UTF-8"><meta name="viewport" content="width=${width},height=${height}"><link rel="stylesheet" href="${cssHref}"><script src="${gsapHref}"></script><style>${MOTION_HYPERFRAMES_CSS}</style></head>
<body><div id="root" data-composition-id="motion-template" data-start="0" data-width="${width}" data-height="${height}" data-duration="${duration}" data-fps="${fps}">${body}</div>
<script>${animation}</script></body></html>`;
}

export type { MotionHyperFramesProps } from "./types.ts";
