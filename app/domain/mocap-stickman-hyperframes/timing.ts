import type { MocapData, ScreenPoint, StickmanPresetConfig } from "./types.ts";

export type MocapFrameState = {
  frame: number;
  cameraX: number;
  scale: number;
  points: Record<string, ScreenPoint>;
  headCenter: ScreenPoint;
  minX: number;
  maxX: number;
  shadowWidth: number;
  bananaX: number;
  bananaY: number;
  bananaRotation: number;
  bananaProgress: number;
  titleOpacity: number;
  impact: number;
  caption: string;
  captionAccent: string;
  checkpointProgress: boolean[];
  speedOpacity: number;
  speedBananaX: number;
  dust: { x: number; y: number; radius: number; fill: string; opacity: number }[];
  preset: StickmanPresetConfig;
};

export const MOCAP_WIDTH = 1080;
export const MOCAP_HEIGHT = 1920;
export const MOCAP_FLOOR_SCREEN_Y = 1550;
const SCALE = 44;
const COLORS = { ink: "#111827", inkSoft: "#243249", yellow: "#ffd234", coral: "#ff6b5f" };

function clamp(value: number, min = 0, max = 1): number { return Math.min(max, Math.max(min, value)); }
function cubicInOut(value: number): number { return value < 0.5 ? 4 * value ** 3 : 1 - ((-2 * value + 2) ** 3) / 2; }
function interpolate(frame: number, start: number, end: number, from: number, to: number, ease: (value: number) => number = (value) => value): number {
  return from + (to - from) * ease(clamp((frame - start) / (end - start)));
}
function project(joint: [number, number, number], cameraX: number, scale: number, floorY: number): ScreenPoint {
  return { x: 300 + (joint[0] - cameraX) * scale, y: MOCAP_FLOOR_SCREEN_Y - (joint[1] - floorY) * scale, depth: joint[2] };
}

export function getMocapFrameState(data: MocapData, rawFrame: number, preset: StickmanPresetConfig): MocapFrameState {
  const frames = data.frames;
  const frame = Math.max(0, Math.min(frames.length - 1, Math.floor(rawFrame)));
  const current = frames[frame];
  const floorY = data.metadata.floorY;
  const scale = interpolate(frame, 34, 82, SCALE, 38, cubicInOut);
  const cameraWindow = frames.slice(Math.max(0, frame - 2), frame + 1).map((entry) => entry.joints.root[0]);
  const rootCameraX = cameraWindow.reduce((sum, value) => sum + value, 0) / Math.max(1, cameraWindow.length) - 6.8;
  const worldXs = Object.values(current.joints).map((joint) => joint[0]);
  const bboxCameraX = (Math.min(...worldXs) + Math.max(...worldXs)) / 2 - 240 / scale;
  const framingBlend = interpolate(frame, 38, 58, 0, 1, cubicInOut);
  const initialX = frames[0].joints.root[0];
  const cameraX = Math.max(initialX, rootCameraX + (bboxCameraX - rootCameraX) * framingBlend);
  const points = Object.fromEntries(Object.entries(current.joints).map(([name, joint]) => [name, project(joint, cameraX, scale, floorY)])) as Record<string, ScreenPoint>;
  const allPoints = Object.values(points);
  const minX = Math.min(...allPoints.map((point) => point.x));
  const maxX = Math.max(...allPoints.map((point) => point.x));
  const shadowWidth = Math.max(130, Math.min(750, (maxX - minX) * 0.75));
  const bananaProgress = interpolate(frame, 67, 92, 0, 1, (value) => 1 - (1 - value) ** 3);
  const bananaWorldX = data.metadata.bananaWorldX + bananaProgress * 3.4;
  const banana = project([bananaWorldX, floorY, 0], cameraX, scale, floorY);
  const headCenter = {
    x: (points.upperneck.x + points.head.x) / 2,
    y: (points.upperneck.y + points.head.y) / 2,
    depth: (points.upperneck.depth + points.head.depth) / 2,
  };
  const titleOpacity = interpolate(frame, 0, 8, 0, 1) * (1 - interpolate(frame, 30, 42, 0, 1));
  const impact = interpolate(frame, 96, 105, 0, 1) * (1 - interpolate(frame, 105, 113, 0, 1));
  const caption = frame < 48 ? "« Ça ne glisse que dans les dessins animés. »" : frame < 84 ? "Test scientifique en cours…" : "Hypothèse confirmée.";
  const captionAccent = frame < 84 ? COLORS.yellow : COLORS.coral;
  const previous = frames[Math.max(0, frame - 3)].joints.root[0];
  const speed = Math.abs(current.joints.root[0] - previous);
  const speedOpacity = clamp((speed - 0.4) / 2.2) * 0.55;
  const dustProgress = clamp((frame - 101) / 25);
  const dust: MocapFrameState["dust"] = dustProgress <= 0 || dustProgress >= 1 ? [] : Array.from({ length: 9 }, (_, index) => {
    const direction = index % 2 === 0 ? -1 : 1;
    const distance = (70 + index * 21) * dustProgress;
    return {
      x: (minX + maxX) / 2 + direction * distance,
      y: MOCAP_FLOOR_SCREEN_Y - 8 - (22 + (index % 3) * 18) * Math.sin(dustProgress * Math.PI),
      radius: (16 - (index % 4) * 2) * (1 - dustProgress * 0.45),
      fill: index % 2 ? "#d8c8b3" : "#efe3d2",
      opacity: Math.sin(dustProgress * Math.PI),
    };
  });
  const speedBananaX = project([data.metadata.bananaWorldX - 4, floorY + 0.2, 0], cameraX, scale, floorY).x;
  return {
    frame, cameraX, scale, points, headCenter, minX, maxX, shadowWidth, bananaX: banana.x,
    bananaY: MOCAP_FLOOR_SCREEN_Y - 3 - Math.sin(bananaProgress * Math.PI) * 45,
    bananaRotation: bananaProgress * 300, bananaProgress, titleOpacity, impact, caption, captionAccent,
    checkpointProgress: data.metadata.checkpoints.map((checkpoint) => frame >= checkpoint.outputFrame),
    speedOpacity, speedBananaX, dust, preset,
  };
}
