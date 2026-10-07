import { buildMocapAnimation } from "./animation.ts";
import { buildMocapFrames } from "./markup.ts";
import { MOCAP_HYPERFRAMES_CSS } from "./styles.ts";
import { DEFAULT_STICKMAN_PRESET, STICKMAN_PRESETS, type MocapCompositionOptions, type MocapData } from "./types.ts";

function escapeAttribute(value: string): string {
  return value.replace(/[&"<>]/gu, (character) => ({ "&": "&amp;", '"': "&quot;", "<": "&lt;", ">": "&gt;" })[character] || character);
}

export function buildMocapHyperFramesComponent(data: MocapData, options: MocapCompositionOptions): string {
  if (data.frames.length !== data.metadata.outputFrames || data.frames.length === 0) throw new Error("Les données Mocap ne respectent pas le nombre d’images annoncé.");
  const fps = options.fps || data.metadata.outputFps;
  const preset = STICKMAN_PRESETS[options.preset || DEFAULT_STICKMAN_PRESET];
  if (!preset) throw new Error("Le preset Stickman demandé n’existe pas.");
  const frames = buildMocapFrames(data, preset);
  const id = escapeAttribute(options.compositionId);
  const cssHref = escapeAttribute(options.stylesheetHref);
  const gsapHref = escapeAttribute(options.gsapHref);
  const duration = data.frames.length / fps;
  const animation = buildMocapAnimation(options, frames, fps);
  return `<!doctype html><html lang="fr"><head><meta charset="UTF-8"><meta name="viewport" content="width=1080,height=1920"><link rel="stylesheet" href="${cssHref}"><script src="${gsapHref}"></script><style>${MOCAP_HYPERFRAMES_CSS}</style></head><body><div id="root" data-composition-id="${id}" data-start="0" data-width="1080" data-height="1920" data-duration="${duration}" data-fps="${fps}"><main id="mocap-scene" class="relative w-full h-full overflow-hidden">${frames[0]}</main></div><script>${animation}</script></body></html>`;
}

export type { MocapCompositionOptions, MocapData, StickmanPreset } from "./types.ts";
