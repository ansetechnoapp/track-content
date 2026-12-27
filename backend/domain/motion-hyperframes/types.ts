import type { MotionTemplateDefinition, TemplateVideoDraft } from "../motion-template-catalog.ts";

export type MotionHyperFramesProps = {
  draft: TemplateVideoDraft;
  template: MotionTemplateDefinition;
  mediaBaseUrl: string;
  width: number;
  height: number;
  fps?: number;
  stylesheetHref: string;
  gsapHref: string;
};

export type MotionHyperFramesSlot = TemplateVideoDraft["slots"][number] & {
  mediaUrl: string;
  start: number;
  duration: number;
  transitionDuration: number;
  motionCycleDuration: number;
};
