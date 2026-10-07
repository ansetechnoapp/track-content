import type { DynamicTextDraft, DynamicTextTemplate } from "../dynamic-text.ts";
import type { DynamicTextCueWindow, DynamicTextHyperFramesProps } from "./types.ts";

export function dynamicTextFrameCount(draft: DynamicTextDraft, fps = 30): number {
  return Math.max(1, Math.round(Math.max(0, draft.durationSeconds) * Math.max(1, fps)));
}

export function dynamicTextDuration(draft: DynamicTextDraft, fps = 30): number {
  return dynamicTextFrameCount(draft, fps) / Math.max(1, fps);
}

export function buildDynamicTextSchedule(draft: DynamicTextDraft, fps = 30): DynamicTextCueWindow[] {
  const count = dynamicTextFrameCount(draft, fps);
  return draft.cues.map((cue) => ({
    id: cue.id,
    text: cue.text,
    startFrame: Math.max(0, Math.min(count - 1, Math.round(cue.startUs * fps / 1_000_000))),
    endFrame: Math.max(1, Math.min(count, Math.round((cue.startUs + cue.durationUs) * fps / 1_000_000))),
    role: cue.role,
    emphasis: cue.emphasis,
  }));
}

export function dynamicTextPropsDuration(props: DynamicTextHyperFramesProps): number {
  return dynamicTextDuration(props.draft, props.fps || 30);
}

export function dynamicTextSafeColor(template: DynamicTextTemplate): string {
  return template.id === "advice-card" ? template.primaryColor : "#f8fafc";
}

function linearChannel(value: number): number {
  const normalized = value / 255;
  return normalized <= 0.04045 ? normalized / 12.92 : ((normalized + 0.055) / 1.055) ** 2.4;
}

function luminance(hex: string): number {
  const channels = hex.match(/[\da-f]{2}/giu)?.map((channel) => linearChannel(Number.parseInt(channel, 16)));
  if (!channels || channels.length < 3) return 0;
  return channels[0] * 0.2126 + channels[1] * 0.7152 + channels[2] * 0.0722;
}

function contrastRatio(first: string, second: string): number {
  const values = [luminance(first), luminance(second)].sort((a, b) => b - a);
  return (values[0] + 0.05) / (values[1] + 0.05);
}

export function dynamicTextAccentColor(accent: string, template: DynamicTextTemplate): string {
  if (template.id !== "advice-card" || !/^#[\da-f]{6}$/iu.test(accent)) return accent;
  const background = "#f4f8e9";
  if (contrastRatio(accent, background) >= 4.5) return accent;
  const channels = accent.slice(1).match(/[\da-f]{2}/giu)?.map((channel) => Number.parseInt(channel, 16)) || [0, 0, 0];
  for (let step = 99; step >= 0; step -= 1) {
    const factor = step / 100;
    const candidate = "#" + channels.map((channel) => Math.round(channel * factor).toString(16).padStart(2, "0")).join("");
    if (contrastRatio(candidate, background) >= 4.5) return candidate;
  }
  return "#172033";
}
