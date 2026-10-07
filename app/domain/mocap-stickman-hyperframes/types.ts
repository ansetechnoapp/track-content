export type Joint = [number, number, number];
export type ScreenPoint = { x: number; y: number; depth: number };
export type MocapFrame = { outputFrame: number; sourceFrame: number; joints: Record<string, Joint> };
export type MocapCheckpoint = { index: number; outputFrame: number; timeSeconds: number; sourceFrame: number; label: string };
export type MocapData = {
  metadata: {
    title: string;
    outputFps: number;
    outputFrames: number;
    durationSeconds: number;
    sourceFps: number;
    sourceStartFrame: number;
    sourceEndFrame: number;
    source: string;
    sourceUrl: string;
    licenseStatement: string;
    projection: string;
    floorY: number;
    bananaWorldX: number;
    checkpoints: MocapCheckpoint[];
  };
  frames: MocapFrame[];
};

export type StickmanPreset = "signature" | "ink" | "business";
export type StickmanPresetConfig = {
  id: StickmanPreset;
  label: string;
  description: string;
  accent: string;
  accessory: "scarf" | "tie" | "none";
};
export type MocapCompositionOptions = {
  compositionId: string;
  stylesheetHref: string;
  gsapHref: string;
  fps?: number;
  preset?: StickmanPreset;
};

export const STICKMAN_PRESETS: Record<StickmanPreset, StickmanPresetConfig> = {
  signature: { id: "signature", label: "Signature jaune", description: "Silhouette noire, visage expressif, mains lisibles et foulard jaune comme marque visuelle du projet.", accent: "#ffc928", accessory: "scarf" },
  ink: { id: "ink", label: "Encre pure", description: "Version très sobre, presque monochrome, destinée aux scènes pédagogiques et aux explications rapides.", accent: "#f6f1e8", accessory: "none" },
  business: { id: "business", label: "Mini-business", description: "Même rig de mouvement avec une cravate graphique pour les scènes de travail, d’argent ou de productivité.", accent: "#ff5d5d", accessory: "tie" },
};
export const DEFAULT_STICKMAN_PRESET: StickmanPreset = "signature";
