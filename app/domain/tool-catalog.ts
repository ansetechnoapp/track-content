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

/** Opening a tool is distinct from validating an action inside it. */
export function toolContextRequirement(tool: ToolId): "none" | "project" | "capcut" {
  switch (tool) {
    case "dossiers": return "none";
    case "media":
    case "scripts":
    case "vectorize":
    case "hyperframes":
    case "motion-hyperframes": return "project";
    default: return "capcut";
  }
}
