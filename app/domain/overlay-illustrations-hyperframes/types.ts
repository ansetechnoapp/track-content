export type OverlayKind = "counter" | "badge" | "stairs" | "status-card" | "compare-bars" | "stat-big";
export type OverlayBeat = { at: number; action: string };
export type OverlayStep = { label: string; tag?: string };
export type OverlayBar = { label: string; value: number };
export type OverlayElements = Record<string, unknown> & {
  steps?: OverlayStep[];
  bars?: OverlayBar[];
};

export type OverlaySceneData = {
  scene: number;
  sceneId: string;
  kind: OverlayKind;
  label: string;
  durationSeconds: number;
  accent: string;
  accent2: string;
  ink: string;
  beats: OverlayBeat[];
  position?: string;
  elements: OverlayElements;
};

export type OverlayHyperFramesProps = {
  scene: OverlaySceneData;
  width: number;
  height: number;
  fps: number;
  stylesheetHref: string;
  gsapHref: string;
};
