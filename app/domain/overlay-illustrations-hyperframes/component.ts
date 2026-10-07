import { buildOverlayAnimation } from "./animation.ts";
import { buildOverlayMarkup } from "./markup.ts";
import { OVERLAY_HYPERFRAMES_CSS } from "./styles.ts";
import { overlayDurationFrames } from "./timing.ts";
import { escapeMarkup } from "./markup.ts";
import type { OverlayHyperFramesProps } from "./types.ts";

export function buildOverlayHyperFramesComponent(props: OverlayHyperFramesProps): string {
  const durationFrames = overlayDurationFrames(props.scene.durationSeconds, props.fps);
  return `<!doctype html><html lang="fr"><head><meta charset="UTF-8"><meta name="viewport" content="width=${props.width},height=${props.height}"><link rel="stylesheet" href="${escapeMarkup(props.stylesheetHref)}"><script src="${escapeMarkup(props.gsapHref)}"></script><style>${OVERLAY_HYPERFRAMES_CSS}</style></head><body>${buildOverlayMarkup(props, durationFrames)}<script>${buildOverlayAnimation(props, durationFrames)}</script></body></html>`;
}

export type { OverlayHyperFramesProps, OverlaySceneData, OverlayElements } from "./types.ts";
