export type StickmanDemoHyperFramesOptions = { stylesheetHref: string; gsapHref: string };
export type StickmanPoint = { x: number; y: number };
export type StickmanPose = {
  head: StickmanPoint; neck: StickmanPoint; shoulder: StickmanPoint; elbowL: StickmanPoint; handL: StickmanPoint;
  elbowR: StickmanPoint; handR: StickmanPoint; hip: StickmanPoint; kneeL: StickmanPoint; ankleL: StickmanPoint;
  kneeR: StickmanPoint; ankleR: StickmanPoint; rotation: number;
  expression: "smile" | "serious" | "sleep" | "shock" | "laugh";
};
export type StickmanDemoScene = { start: number; end: number; label: string; title: string; detail: string; accent: string; bg: string };
export const STICKMAN_DEMO_HYPERFRAMES = Object.freeze({ compositionId: "stickman-demo", width: 1080, height: 1920, fps: 30, frameCount: 1800, durationSeconds: 60 });
