import type { DynamicTextDraft, DynamicTextTemplate } from "../dynamic-text.ts";

export type DynamicTextHyperFramesProps = {
  draft: DynamicTextDraft;
  template: DynamicTextTemplate;
  width: number;
  height: number;
  fps?: number;
  stylesheetHref: string;
  gsapHref: string;
};

export type DynamicTextCueWindow = {
  id: string;
  text: string;
  startFrame: number;
  endFrame: number;
  role: string;
  emphasis: boolean;
};
