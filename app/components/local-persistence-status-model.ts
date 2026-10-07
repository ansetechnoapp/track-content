import type { LocalPersistenceRecord } from "../store/local-persistence-slice";
import type { CompilationTemplate } from "../domain/compilation";
import type { FrameAnimationTemplate } from "../domain/frame-animation";
import type { MediaAsset, ToolRun } from "../domain/tools-workspace";
import type { CapCutTransitionTemplate } from "../store/preferences-slice";
import type { AtlasProjectState } from "../store/atlas-slice";
import type { MotionProjectSnapshot } from "../store/motion-slice";
import type { DynamicTextProjectSnapshot } from "../store/dynamic-text-slice";
import type { QuizVideoProjectSnapshot } from "../store/quiz-slice";
import { toolsStorageOwner, TOOLS_STATE_STORAGE_PREFIX } from "../store/tools-slice.ts";

export type LocalPersistenceRetryState = {
  theme: "light" | "dark";
  customProductionNiches: string[];
  customProductionTypes: string[];
  capcutTemplates: CapCutTransitionTemplate[];
  frameAnimationTemplates: FrameAnimationTemplate[];
  compilationTemplates: CompilationTemplate[];
  preferencesByKey: Record<string, LocalPersistenceRecord>;
  ownerKey: string;
  ownerGeneration: number;
  assets: MediaAsset[];
  runs: ToolRun[];
  quizVideoByProjectId: Record<string, QuizVideoProjectSnapshot>;
  motionByProjectId: Record<string, MotionProjectSnapshot>;
  dynamicTextByProjectId: Record<string, DynamicTextProjectSnapshot>;
  atlasByProjectId: Record<string, AtlasProjectState>;
};

export const LOCAL_PERSISTENCE_KEYS = {
  theme: "track-content:studio-theme:v1",
  niches: "track-content-production-niches-v1",
  types: "track-content-production-types-v1",
  capcutTemplates: "track-content-capcut-transition-templates",
  frameAnimationTemplates: "track-content-frame-animation-templates-v1",
  compilationTemplates: "track-content-compilation-templates-v1",
  tools: TOOLS_STATE_STORAGE_PREFIX,
  quizVideo: "track-content:quiz-video:v1",
  motion: "track-content:motion-studio:v2",
  dynamicText: "track-content:dynamic-text:v1",
  atlas: "content-atlas:v2",
} as const;

export type LocalPersistenceRetry =
  | { kind: "theme-write"; value: "light" | "dark" }
  | { kind: "theme-read" }
  | { kind: "production-library-write"; library: "niches" | "types"; values: string[] }
  | { kind: "template-write"; library: "capcutTemplates"; values: CapCutTransitionTemplate[] }
  | { kind: "template-write"; library: "frameAnimationTemplates"; values: FrameAnimationTemplate[] }
  | { kind: "template-write"; library: "compilationTemplates"; values: CompilationTemplate[] }
  | { kind: "preferences-read" }
  | { kind: "tools-snapshot-write"; ownerKey: string; ownerGeneration: number }
  | { kind: "tools-snapshot-remove"; ownerKey: string; ownerGeneration: number }
  | { kind: "tools-read"; ownerKey: string }
  | { kind: "quiz-video-write"; projectId: string; snapshot: QuizVideoProjectSnapshot }
  | { kind: "quiz-video-read" | "quiz-video-remove"; projectId: string }
  | { kind: "motion-write"; projectId: string; snapshot: MotionProjectSnapshot }
  | { kind: "motion-read" | "motion-remove"; projectId: string }
  | { kind: "dynamic-text-write"; projectId: string; snapshot: DynamicTextProjectSnapshot }
  | { kind: "dynamic-text-read" | "dynamic-text-remove"; projectId: string }
  | { kind: "atlas-write"; projectId: string; snapshot: AtlasProjectState }
  | { kind: "atlas-read" | "atlas-remove"; projectId: string };

export function localPersistenceOperationLabel(operation: LocalPersistenceRecord["operation"]): string {
  if (operation === "read") return "Lecture du stockage local";
  if (operation === "remove") return "Suppression du stockage local";
  return "Enregistrement local";
}

function projectIdFromKey(key: string, prefix: string): string | null {
  if (key === prefix) return "";
  return key.startsWith(`${prefix}:`) ? key.slice(prefix.length + 1) : null;
}

function projectStateKey(projectId: string) {
  return projectId || "__global__";
}

function preferencesReadIsSafe(key: string, state: LocalPersistenceRetryState) {
  const preferenceKeys = [
    LOCAL_PERSISTENCE_KEYS.niches,
    LOCAL_PERSISTENCE_KEYS.types,
    LOCAL_PERSISTENCE_KEYS.capcutTemplates,
    LOCAL_PERSISTENCE_KEYS.frameAnimationTemplates,
    LOCAL_PERSISTENCE_KEYS.compilationTemplates,
  ];
  return preferenceKeys.includes(key as typeof preferenceKeys[number]) && preferenceKeys.every((candidate) => {
    const previous = state.preferencesByKey[candidate];
    return !previous || previous.operation !== "write" || (previous.status !== "pending" && previous.status !== "failed");
  });
}

export function getLocalPersistenceRetryAction(
  key: string,
  record: LocalPersistenceRecord,
  state: LocalPersistenceRetryState,
): LocalPersistenceRetry | null {
  if (record.status !== "failed") return null;

  const toolsOwnerKey = toolsStorageOwner(key);
  if (toolsOwnerKey && toolsOwnerKey === state.ownerKey) {
    if (record.operation === "write") return { kind: "tools-snapshot-write", ownerKey: toolsOwnerKey, ownerGeneration: state.ownerGeneration };
    if (record.operation === "read") return { kind: "tools-read", ownerKey: toolsOwnerKey };
    if (record.operation === "remove") return { kind: "tools-snapshot-remove", ownerKey: toolsOwnerKey, ownerGeneration: state.ownerGeneration };
  }

  if (record.operation === "write") {
    if (key === LOCAL_PERSISTENCE_KEYS.theme) return { kind: "theme-write", value: state.theme };
    if (key === LOCAL_PERSISTENCE_KEYS.niches) return { kind: "production-library-write", library: "niches", values: state.customProductionNiches };
    if (key === LOCAL_PERSISTENCE_KEYS.types) return { kind: "production-library-write", library: "types", values: state.customProductionTypes };
    if (key === LOCAL_PERSISTENCE_KEYS.capcutTemplates) return { kind: "template-write", library: "capcutTemplates", values: state.capcutTemplates };
    if (key === LOCAL_PERSISTENCE_KEYS.frameAnimationTemplates) return { kind: "template-write", library: "frameAnimationTemplates", values: state.frameAnimationTemplates };
    if (key === LOCAL_PERSISTENCE_KEYS.compilationTemplates) return { kind: "template-write", library: "compilationTemplates", values: state.compilationTemplates };
    const quizVideoProjectId = projectIdFromKey(key, LOCAL_PERSISTENCE_KEYS.quizVideo);
    if (quizVideoProjectId !== null) {
      const snapshot = state.quizVideoByProjectId[projectStateKey(quizVideoProjectId)];
      return snapshot ? { kind: "quiz-video-write", projectId: quizVideoProjectId, snapshot } : null;
    }
    const motionProjectId = projectIdFromKey(key, LOCAL_PERSISTENCE_KEYS.motion);
    if (motionProjectId !== null) {
      const snapshot = state.motionByProjectId[projectStateKey(motionProjectId)];
      return snapshot ? { kind: "motion-write", projectId: motionProjectId, snapshot } : null;
    }
    const dynamicTextProjectId = projectIdFromKey(key, LOCAL_PERSISTENCE_KEYS.dynamicText);
    if (dynamicTextProjectId !== null) {
      const snapshot = state.dynamicTextByProjectId[projectStateKey(dynamicTextProjectId)];
      return snapshot ? { kind: "dynamic-text-write", projectId: dynamicTextProjectId, snapshot } : null;
    }
    const atlasProjectId = projectIdFromKey(key, LOCAL_PERSISTENCE_KEYS.atlas);
    if (atlasProjectId !== null) {
      const snapshot = state.atlasByProjectId[atlasProjectId];
      return snapshot ? { kind: "atlas-write", projectId: atlasProjectId, snapshot } : null;
    }
  }

  if (record.operation === "read") {
    if (key === LOCAL_PERSISTENCE_KEYS.theme) return { kind: "theme-read" };
    if (preferencesReadIsSafe(key, state)) return { kind: "preferences-read" };
    const quizVideoProjectId = projectIdFromKey(key, LOCAL_PERSISTENCE_KEYS.quizVideo);
    if (quizVideoProjectId !== null) return { kind: "quiz-video-read", projectId: quizVideoProjectId };
    const motionProjectId = projectIdFromKey(key, LOCAL_PERSISTENCE_KEYS.motion);
    if (motionProjectId !== null) return { kind: "motion-read", projectId: motionProjectId };
    const dynamicTextProjectId = projectIdFromKey(key, LOCAL_PERSISTENCE_KEYS.dynamicText);
    if (dynamicTextProjectId !== null) return { kind: "dynamic-text-read", projectId: dynamicTextProjectId };
    const atlasProjectId = projectIdFromKey(key, LOCAL_PERSISTENCE_KEYS.atlas);
    if (atlasProjectId !== null) return { kind: "atlas-read", projectId: atlasProjectId };
  }

  if (record.operation === "remove") {
    const quizVideoProjectId = projectIdFromKey(key, LOCAL_PERSISTENCE_KEYS.quizVideo);
    if (quizVideoProjectId !== null) return { kind: "quiz-video-remove", projectId: quizVideoProjectId };
    const motionProjectId = projectIdFromKey(key, LOCAL_PERSISTENCE_KEYS.motion);
    if (motionProjectId !== null) return { kind: "motion-remove", projectId: motionProjectId };
    const dynamicTextProjectId = projectIdFromKey(key, LOCAL_PERSISTENCE_KEYS.dynamicText);
    if (dynamicTextProjectId !== null) return { kind: "dynamic-text-remove", projectId: dynamicTextProjectId };
    const atlasProjectId = projectIdFromKey(key, LOCAL_PERSISTENCE_KEYS.atlas);
    if (atlasProjectId !== null) return { kind: "atlas-remove", projectId: atlasProjectId };
  }

  return null;
}
