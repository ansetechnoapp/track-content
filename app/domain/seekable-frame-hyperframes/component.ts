import { buildSeekableFrameAnimation } from "./animation.ts";
import { buildSeekableFrameMarkup, escapeHtmlAttribute } from "./markup.ts";
import { SEEKABLE_FRAME_HYPERFRAMES_CSS } from "./styles.ts";
import { frameSequenceDuration } from "./timing.ts";
import type { SeekableFrameHyperFramesProps } from "./types.ts";

export function buildSeekableFrameHyperFramesComponent(props: SeekableFrameHyperFramesProps): string {
  const duration = frameSequenceDuration(props.frames.length, props.fps);
  const cssHref = escapeHtmlAttribute(props.stylesheetHref);
  const gsapHref = escapeHtmlAttribute(props.gsapHref);
  return `<!doctype html><html lang="fr"><head><meta charset="UTF-8"><meta name="viewport" content="width=${props.width},height=${props.height}"><link rel="stylesheet" href="${cssHref}"><script src="${gsapHref}"></script><style>${SEEKABLE_FRAME_HYPERFRAMES_CSS}</style></head><body>${buildSeekableFrameMarkup(props, duration)}<script>${buildSeekableFrameAnimation(props)}</script></body></html>`;
}

export type { SeekableFrameHyperFramesProps } from "./types.ts";
