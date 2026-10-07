export type CodexTrainingHyperFramesOptions = {
  stylesheetHref: string;
  gsapHref: string;
};

export type CodexTrainingScene = {
  title: string;
  kicker: string;
  caption: string;
  accent: string;
  kind: "hook" | "context" | "prompt" | "plan" | "work" | "adjust" | "review" | "close";
};

export const CODEX_TRAINING_HYPERFRAMES = Object.freeze({
  compositionId: "codex-training",
  width: 1080,
  height: 1920,
  fps: 30,
  frameCount: 1800,
  durationSeconds: 60,
  sceneFrames: [240, 240, 240, 240, 240, 240, 240, 120] as const,
});