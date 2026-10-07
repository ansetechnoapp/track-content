import { buildQuizVideoAnimation } from "./animation.ts";
import { buildQuizVideoMarkup } from "./markup.ts";
import { QUIZ_VIDEO_HYPERFRAMES_CSS } from "./styles.ts";
import { quizVideoTiming } from "./timing.ts";
import type { QuizVideoHyperFramesProps } from "./types.ts";

function attr(value: string): string {
  return value.replace(/[&"<>]/gu, (character) => ({ "&": "&amp;", '"': "&quot;", "<": "&lt;", ">": "&gt;" })[character] || character);
}

export function buildQuizVideoHyperFramesComponent(props: QuizVideoHyperFramesProps): string {
  const fps = Math.max(1, props.fps || 30);
  const timing = quizVideoTiming(props.draft.durationSeconds, fps);
  return "<!doctype html><html lang=\"fr\"><head><meta charset=\"UTF-8\"><meta name=\"viewport\" content=\"width="
    + props.width + ",height=" + props.height + "\"><link rel=\"stylesheet\" href=\"" + attr(props.stylesheetHref)
    + "\"><script src=\"" + attr(props.gsapHref) + "\"></script><style>" + QUIZ_VIDEO_HYPERFRAMES_CSS
    + "</style></head><body><div id=\"root\" data-composition-id=\"quiz-video\" data-start=\"0\" data-width=\""
    + props.width + "\" data-height=\"" + props.height + "\" data-duration=\"" + timing.duration + "\" data-fps=\""
    + fps + "\">" + buildQuizVideoMarkup(props.draft, props.template) + "</div><script>"
    + buildQuizVideoAnimation(props.draft, props.template, fps) + "</script></body></html>";
}

export type { QuizVideoHyperFramesProps } from "./types.ts";
