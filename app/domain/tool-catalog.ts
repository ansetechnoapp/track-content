export const TOOL_IDS = [
  "speech",
  "captures",
  "voice",
  "audio",
  "capcut",
  "reuse",
  "comparison",
  "motion",
  "motion-hyperframes",
  "dynamic-text",
  "quiz-video",
  "frame-animation",
  "visual-variation",
  "compilation",
  "hyperframes",
  "vectorize",
  "scripts",
  "dossiers",
  "media",
] as const;

export type ToolId = typeof TOOL_IDS[number];
