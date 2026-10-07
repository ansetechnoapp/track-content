import type { MotionCanvasAnimationMode, MotionCanvasBackgroundMode, MotionCanvasPalette, MotionCanvasSequence } from "../../lib/motion-export-canvas.ts";

export type MotionSequenceHyperFramesEntry = {
  sequence: MotionCanvasSequence;
  values: Record<string, string>;
  durationSeconds: number;
};

export type MotionSequenceHyperFramesProps = {
  entries: MotionSequenceHyperFramesEntry[];
  palette: MotionCanvasPalette;
  accent: string;
  secondary: string;
  font: string;
  backgroundMode: MotionCanvasBackgroundMode;
  backgroundColor: string;
  animationMode: MotionCanvasAnimationMode;
  intensity: number;
  transparent: boolean;
  audioUrl?: string;
  houseVideoUrl?: string;
  width: number;
  height: number;
  fps: number;
  stylesheetHref: string;
  gsapHref: string;
};
