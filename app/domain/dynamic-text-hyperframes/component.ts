import { buildDynamicTextAnimationFromProps } from "./animation.ts";
import { buildDynamicTextMarkup } from "./markup.ts";
import { DYNAMIC_TEXT_HYPERFRAMES_CSS } from "./styles.ts";
import { buildDynamicTextSchedule, dynamicTextPropsDuration } from "./timing.ts";
import type { DynamicTextHyperFramesProps } from "./types.ts";

function attr(value: string): string {
  return value.replace(/[&"<>]/gu, (character) => ({ "&": "&amp;", '"': "&quot;", "<": "&lt;", ">": "&gt;" })[character] || character);
}

export function buildDynamicTextHyperFramesComponent(props: DynamicTextHyperFramesProps): string {
  const fps = Math.max(1, props.fps || 30);
  const duration = dynamicTextPropsDuration(props);
  const body = buildDynamicTextMarkup(props.draft, props.template, buildDynamicTextSchedule(props.draft, fps));
  return "<!doctype html><html lang=\"fr\"><head><meta charset=\"UTF-8\"><meta name=\"viewport\" content=\"width="
    + props.width + ",height=" + props.height + "\"><link rel=\"stylesheet\" href=\"" + attr(props.stylesheetHref)
    + "\"><script src=\"" + attr(props.gsapHref) + "\"></script><style>" + DYNAMIC_TEXT_HYPERFRAMES_CSS
    + "</style></head><body><div id=\"root\" data-composition-id=\"dynamic-text\" data-start=\"0\" data-width=\""
    + props.width + "\" data-height=\"" + props.height + "\" data-duration=\"" + duration + "\" data-fps=\""
    + fps + "\">" + body + "</div><script>" + buildDynamicTextAnimationFromProps(props) + "</script></body></html>";
}

export type { DynamicTextHyperFramesProps } from "./types.ts";
