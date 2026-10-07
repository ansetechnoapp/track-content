import type { SeekableFrameHyperFramesProps } from "./types.ts";

export function escapeHtmlAttribute(value: string): string {
  return value.replace(/[&"<>]/gu, (character) => ({ "&": "&amp;", '"': "&quot;", "<": "&lt;", ">": "&gt;" })[character] || character);
}

export function buildSeekableFrameMarkup(props: Pick<SeekableFrameHyperFramesProps, "compositionId" | "width" | "height" | "fps" | "frames">, duration: number): string {
  const id = escapeHtmlAttribute(props.compositionId);
  const initialFrame = props.frames[0] || "";
  return `<div id="root" class="clip relative h-full w-full overflow-hidden" data-composition-id="${id}" data-start="0" data-width="${props.width}" data-height="${props.height}" data-duration="${duration}" data-fps="${props.fps}"><main id="frame-stage" class="relative h-full w-full overflow-hidden">${initialFrame}</main></div>`;
}
