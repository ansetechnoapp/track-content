import type { QuizVideoDraft, QuizVideoTemplate } from "../quiz-video.ts";

export type QuizVideoHyperFramesProps = {
  draft: QuizVideoDraft;
  template: QuizVideoTemplate;
  width: number;
  height: number;
  fps?: number;
  stylesheetHref: string;
  gsapHref: string;
};

export type QuizVideoTiming = {
  duration: number;
  frameCount: number;
  fps: number;
  introStart: number;
  introEnd: number;
  flagStart: number;
  flagEnd: number;
  optionsStart: number;
  optionsEnd: number;
  revealStart: number;
  revealEnd: number;
  explanationStart: number;
  explanationEnd: number;
  ctaStart: number;
  ctaEnd: number;
  timerStart: number;
  extended: boolean;
};
