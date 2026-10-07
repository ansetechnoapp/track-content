import type { QuizVideoHyperFramesProps, QuizVideoTiming } from "./types.ts";

export function quizVideoTiming(durationSeconds: number, fps = 30): QuizVideoTiming {
  const rate = Math.max(1, fps);
  const frames = Math.max(1, Math.round(Math.max(0, durationSeconds) * rate));
  const duration = frames / rate;
  const extended = duration >= 8;
  const revealStart = extended ? Math.max(5.8, duration - 3.2) : Math.max(3.45, duration - 1.55);
  const revealEnd = Math.min(duration - 0.65, revealStart + 0.85);
  const explanationStart = Math.min(revealEnd - 0.15, revealStart + 0.58);
  const ctaStart = extended ? Math.max(explanationStart + 0.75, duration - 1.15) : Math.max(explanationStart + 0.3, duration - 0.55);
  return {
    duration, frameCount: frames, fps: rate,
    introStart: 0, introEnd: .8,
    flagStart: .55, flagEnd: 1.35,
    optionsStart: 1.35, optionsEnd: extended ? 2.25 : 2.1,
    revealStart, revealEnd,
    explanationStart, explanationEnd: Math.min(duration - .3, explanationStart + .7),
    ctaStart, ctaEnd: Math.max(ctaStart + .2, duration - .15),
    timerStart: extended ? 2.25 : 2.1,
    extended,
  };
}

export function quizVideoPropsTiming(props: QuizVideoHyperFramesProps): QuizVideoTiming {
  return quizVideoTiming(props.draft.durationSeconds, props.fps || 30);
}
