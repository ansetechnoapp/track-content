import { buildStickmanDemoAnimation } from "./animation.ts";
import { buildStickmanDemoMarkup } from "./markup.ts";
import { STICKMAN_DEMO_HYPERFRAMES_CSS } from "./styles.ts";
import { STICKMAN_DEMO_HYPERFRAMES, type StickmanDemoHyperFramesOptions } from "./types.ts";
import { escapeHtmlAttribute } from "../seekable-frame-hyperframes/markup.ts";

export function buildStickmanDemoHyperFramesComponent(options: StickmanDemoHyperFramesOptions): string {
  return `<!doctype html><html lang="fr"><head><meta charset="UTF-8"><meta name="viewport" content="width=${STICKMAN_DEMO_HYPERFRAMES.width},height=${STICKMAN_DEMO_HYPERFRAMES.height}"><link rel="stylesheet" href="${escapeHtmlAttribute(options.stylesheetHref)}"><script src="${escapeHtmlAttribute(options.gsapHref)}"></script><style>${STICKMAN_DEMO_HYPERFRAMES_CSS}</style></head><body>${buildStickmanDemoMarkup()}<script>${buildStickmanDemoAnimation()}</script></body></html>`;
}

export type { StickmanDemoHyperFramesOptions } from "./types.ts";

