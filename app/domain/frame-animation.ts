export type FrameAnimationLayout = "flipbook" | "photo-montage" | "collage" | "filmstrip" | "cards" | "grid";
export type FrameAnimationOrder = "chronological" | "reverse" | "ping-pong";
export type FrameAnimationMotion = "none" | "zoom-in" | "zoom-out" | "pan";
export type FrameAnimationTransition = "cut" | "crossfade" | "flash" | "slide";

export type FrameAnimationTemplate = {
  version: 1;
  id: string;
  name: string;
  layout: FrameAnimationLayout;
  order: FrameAnimationOrder;
  motion: FrameAnimationMotion;
  transition: FrameAnimationTransition;
  intensity: number;
  background: string;
  accent: string;
  gap: number;
  heroCount: number;
};

const FRAME_ANIMATION_LAYOUTS: FrameAnimationLayout[] = ["flipbook", "photo-montage", "collage", "filmstrip", "cards", "grid"];
const FRAME_ANIMATION_ORDERS: FrameAnimationOrder[] = ["chronological", "reverse", "ping-pong"];
const FRAME_ANIMATION_MOTIONS: FrameAnimationMotion[] = ["none", "zoom-in", "zoom-out", "pan"];
const FRAME_ANIMATION_TRANSITIONS: FrameAnimationTransition[] = ["cut", "crossfade", "flash", "slide"];
const COLOR_PATTERN = /^#[0-9a-fA-F]{6}$/;

export const FRAME_ANIMATION_TEMPLATES: FrameAnimationTemplate[] = [
  { version: 1, id: "flipbook", name: "Flipbook rapide", layout: "flipbook", order: "chronological", motion: "none", transition: "cut", intensity: 0.8, background: "#09090b", accent: "#f8fafc", gap: 0, heroCount: 12 },
  { version: 1, id: "photo-montage", name: "Montage photo animé", layout: "photo-montage", order: "chronological", motion: "zoom-in", transition: "crossfade", intensity: 0.55, background: "#111827", accent: "#fbbf24", gap: 10, heroCount: 12 },
  { version: 1, id: "collage", name: "Collage animé", layout: "collage", order: "ping-pong", motion: "pan", transition: "slide", intensity: 0.7, background: "#18181b", accent: "#67e8f9", gap: 18, heroCount: 9 },
  { version: 1, id: "filmstrip", name: "Pellicule", layout: "filmstrip", order: "chronological", motion: "zoom-out", transition: "cut", intensity: 0.4, background: "#020617", accent: "#f8fafc", gap: 6, heroCount: 15 },
  { version: 1, id: "cards", name: "Cartes éditoriales", layout: "cards", order: "chronological", motion: "pan", transition: "flash", intensity: 0.6, background: "#0f172a", accent: "#a7f3d0", gap: 22, heroCount: 8 },
  { version: 1, id: "grid", name: "Grille dynamique", layout: "grid", order: "chronological", motion: "none", transition: "crossfade", intensity: 0.35, background: "#030712", accent: "#c4b5fd", gap: 12, heroCount: 16 },
];

export function clampFrameAnimationTemplate(template: FrameAnimationTemplate): FrameAnimationTemplate {
  const candidate = template || ({} as FrameAnimationTemplate);
  return {
    ...candidate,
    version: 1,
    id: String(candidate.id || `custom-${Date.now()}`).slice(0, 80),
    name: String(candidate.name || "").trim().slice(0, 80) || "Template personnalisé",
    layout: FRAME_ANIMATION_LAYOUTS.includes(candidate.layout) ? candidate.layout : "flipbook",
    order: FRAME_ANIMATION_ORDERS.includes(candidate.order) ? candidate.order : "chronological",
    motion: FRAME_ANIMATION_MOTIONS.includes(candidate.motion) ? candidate.motion : "none",
    transition: FRAME_ANIMATION_TRANSITIONS.includes(candidate.transition) ? candidate.transition : "cut",
    intensity: Math.min(1, Math.max(0, Number(candidate.intensity) || 0)),
    background: COLOR_PATTERN.test(String(candidate.background || "")) ? String(candidate.background) : "#09090b",
    accent: COLOR_PATTERN.test(String(candidate.accent || "")) ? String(candidate.accent) : "#f8fafc",
    gap: Math.min(80, Math.max(0, Math.round(Number(candidate.gap) || 0))),
    heroCount: Math.min(30, Math.max(4, Math.round(Number(candidate.heroCount) || 12))),
  };
}
