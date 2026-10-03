import React from "react";
import { Composition, type AnyZodObject } from "remotion";
import { createTemplateVideoDraft, durationInFrames, getMotionTemplate, motionTemplateDimensions, MOTION_TEMPLATE_DEFAULT_DURATION_SECONDS, MOTION_TEMPLATE_FPS } from "../app/domain/motion-template-catalog";
import { TemplateVideoComposition, type TemplateVideoCompositionProps } from "./TemplateVideoComposition";
import { createDynamicTextDraft, DYNAMIC_TEXT_DEFAULT_DURATION_SECONDS, DYNAMIC_TEXT_FPS, getDynamicTextTemplate } from "../app/domain/dynamic-text";
import { DynamicTextComposition, type DynamicTextCompositionProps } from "./DynamicTextComposition";
import { createQuizVideoDraft, getQuizVideoTemplate, QUIZ_VIDEO_DEFAULT_DURATION_SECONDS, QUIZ_VIDEO_FPS } from "../app/domain/quiz-video";
import { QuizVideoComposition, type QuizVideoCompositionProps } from "./QuizVideoComposition";
import { MotionSequenceComposition, type MotionSequenceCompositionProps } from "./MotionSequenceComposition";

const defaultDraft = createTemplateVideoDraft();
const defaultTemplate = getMotionTemplate(defaultDraft.templateId);
const defaultDynamicTextDraft = createDynamicTextDraft();
const defaultDynamicTextTemplate = getDynamicTextTemplate(defaultDynamicTextDraft.templateId);
const defaultQuizDraft = createQuizVideoDraft();
const defaultQuizTemplate = getQuizVideoTemplate(defaultQuizDraft.templateId);
const defaultMotionSequenceProps: MotionSequenceCompositionProps = {
  format: "9:16",
  entries: [{ sequence: { key: "intro", title: "Intro titre", family: "Intros", description: "Faire apparaître un titre fort." }, values: { eyebrow: "HOOK D'OUVERTURE", headline: "ATTENDS.", support: "Ce que tu vas voir change tout" }, durationSeconds: 3.2 }],
  palette: { background: "#080a12" },
  accent: "#ff385c",
  secondary: "#00d4ff",
  font: "Space Grotesk",
  backgroundMode: "gradient",
  backgroundColor: "#080a12",
  animationMode: "smooth",
  intensity: 72,
  transparent: false,
};

function calculateMotionSequenceMetadata(props: MotionSequenceCompositionProps) {
  const width = props.format === "16:9" ? 1280 : 720;
  const height = props.format === "16:9" ? 720 : props.format === "1:1" ? 720 : 1280;
  const durationInFrames = Math.max(1, props.entries.reduce((sum, entry) => sum + Math.max(1, Math.round(Math.max(1.5, Math.min(8, entry.durationSeconds)) * 30)), 0));
  return { durationInFrames, width, height };
}

export const RemotionRoot: React.FC = () => (
  <>
    <Composition<AnyZodObject, TemplateVideoCompositionProps>
      id="TemplateVideo"
      component={TemplateVideoComposition}
      durationInFrames={durationInFrames(MOTION_TEMPLATE_DEFAULT_DURATION_SECONDS)}
      fps={MOTION_TEMPLATE_FPS}
      width={1080}
      height={1920}
      defaultProps={{ draft: defaultDraft, template: defaultTemplate }}
      calculateMetadata={({ props }) => ({
        // The composition props are validated by the TypeScript generic above.
        // eslint-disable-next-line react/prop-types
        durationInFrames: durationInFrames(props.draft.durationSeconds),
        // eslint-disable-next-line react/prop-types
        width: motionTemplateDimensions(props.draft.format).width,
        // eslint-disable-next-line react/prop-types
        height: motionTemplateDimensions(props.draft.format).height,
      })}
    />
    <Composition<AnyZodObject, DynamicTextCompositionProps>
      id="DynamicText"
      component={DynamicTextComposition}
      durationInFrames={DYNAMIC_TEXT_DEFAULT_DURATION_SECONDS * DYNAMIC_TEXT_FPS}
      fps={DYNAMIC_TEXT_FPS}
      width={1080}
      height={1920}
      defaultProps={{ draft: defaultDynamicTextDraft, template: defaultDynamicTextTemplate }}
      calculateMetadata={({ props }) => ({
        // eslint-disable-next-line react/prop-types
        durationInFrames: Math.max(1, Math.round(props.draft.durationSeconds * DYNAMIC_TEXT_FPS)),
      })}
    />
    <Composition<AnyZodObject, QuizVideoCompositionProps>
      id="QuizVideo"
      component={QuizVideoComposition}
      durationInFrames={QUIZ_VIDEO_DEFAULT_DURATION_SECONDS * QUIZ_VIDEO_FPS}
      fps={QUIZ_VIDEO_FPS}
      width={1080}
      height={1920}
      defaultProps={{ draft: defaultQuizDraft, template: defaultQuizTemplate }}
      calculateMetadata={({ props }) => ({
        // eslint-disable-next-line react/prop-types
        durationInFrames: Math.max(1, Math.round(props.draft.durationSeconds * QUIZ_VIDEO_FPS)),
      })}
    />
    <Composition<AnyZodObject, MotionSequenceCompositionProps>
      id="MotionSequences"
      component={MotionSequenceComposition}
      durationInFrames={96}
      fps={30}
      width={720}
      height={1280}
      defaultProps={defaultMotionSequenceProps}
      calculateMetadata={({ props }) => calculateMotionSequenceMetadata(props)}
    />
  </>
);
