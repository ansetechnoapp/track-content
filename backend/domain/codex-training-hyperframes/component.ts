import { buildCodexTrainingAnimation } from "./animation.ts";
import { buildCodexTrainingMarkup } from "./markup.ts";
import { CODEX_TRAINING_HYPERFRAMES_CSS } from "./styles.ts";
import { CODEX_TRAINING_HYPERFRAMES, type CodexTrainingHyperFramesOptions } from "./types.ts";

function escapeAttribute(value: string): string {
  return value.replace(/[&<>"']/gu, (char) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", "\"": "&quot;", "'": "&#39;" })[char] ?? char);
}

export function buildCodexTrainingHyperFramesComponent(options: CodexTrainingHyperFramesOptions): string {
  return `<!doctype html><html lang="fr"><head><meta charset="UTF-8"><meta name="viewport" content="width=${CODEX_TRAINING_HYPERFRAMES.width},height=${CODEX_TRAINING_HYPERFRAMES.height}"><link rel="stylesheet" href="${escapeAttribute(options.stylesheetHref)}"><script src="${escapeAttribute(options.gsapHref)}"></script><style>${CODEX_TRAINING_HYPERFRAMES_CSS}</style></head><body><div id="root" data-composition-id="${CODEX_TRAINING_HYPERFRAMES.compositionId}" data-start="0" data-width="${CODEX_TRAINING_HYPERFRAMES.width}" data-height="${CODEX_TRAINING_HYPERFRAMES.height}" data-duration="${CODEX_TRAINING_HYPERFRAMES.durationSeconds}" data-fps="${CODEX_TRAINING_HYPERFRAMES.fps}">${buildCodexTrainingMarkup()}</div><script>${buildCodexTrainingAnimation()}</script></body></html>`;
}

export type { CodexTrainingHyperFramesOptions } from "./types.ts";