import { buildVectorizationTestAnimation, buildVectorizeAnimation } from "./animation.ts";
import { buildSvgMarkup } from "./markup.ts";
import { VECTORIZATION_HYPERFRAMES_CSS } from "./styles.ts";
import type { HyperFramesCompositionOptions, SvgNode } from "./types.ts";
import { vectorizationTestTransforms, vectorizeTransforms } from "./timing.ts";

function escapeAttribute(value: string): string {
  return value.replace(/[&"<>]/gu, (character) => ({ "&": "&amp;", '"': "&quot;", "<": "&lt;", ">": "&gt;" })[character] || character);
}

function buildComponent(
  tree: SvgNode,
  options: HyperFramesCompositionOptions,
  animation: (options: HyperFramesCompositionOptions) => string,
  transforms: (frame: number) => ReturnType<typeof vectorizeTransforms>,
): string {
  const duration = options.durationFrames / options.fps;
  const stylesheet = escapeAttribute(options.stylesheetHref);
  const gsap = escapeAttribute(options.gsapHref);
  const markup = buildSvgMarkup(tree, transforms(0));
  return `<!doctype html><html lang="fr"><head><meta charset="UTF-8"><meta name="viewport" content="width=${options.width},height=${options.height}"><link rel="stylesheet" href="${stylesheet}"><script src="${gsap}"></script><style>${VECTORIZATION_HYPERFRAMES_CSS}</style></head><body><div id="root" data-composition-id="${escapeAttribute(options.compositionId)}" data-start="0" data-width="${options.width}" data-height="${options.height}" data-duration="${duration}" data-fps="${options.fps}"><main class="relative w-full h-full overflow-hidden">${markup}</main></div><script>${animation(options)}</script></body></html>`;
}

export function buildVectorizeHyperFramesComponent(tree: SvgNode, options: HyperFramesCompositionOptions): string {
  return buildComponent(tree, options, buildVectorizeAnimation, vectorizeTransforms);
}

export function buildVectorizationTestHyperFramesComponent(tree: SvgNode, options: HyperFramesCompositionOptions): string {
  return buildComponent(tree, options, buildVectorizationTestAnimation, vectorizationTestTransforms);
}

export type { HyperFramesCompositionOptions, SvgNode } from "./types.ts";
